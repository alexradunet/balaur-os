// Balaur OS cockpit: a strip under the terminals for building the OS in its VM.
//   VM         the power button, and lamps for QEMU, the guest's sshd, the ISO and the disk
//   SNAPSHOTS  how many and the latest; SNAP saves one, SHOT shows the VM's display
//   PLAN       PLAN.md's open decisions (click: read it beside the terminal), git state
// The same mod draws three views, picked by props.view: "dash" (the strip), "display" (a
// window with the VM's screen) and "plan" (PLAN.md as Markdown in a pane).
// Every action goes through vm/vm.sh, so the cockpit, a person and an agent share one tool.
import { View, div, image } from "gpui-kit";
import { h_flex, v_flex, TextView } from "gpui-base";
import {
  exec, hc, terminals, panes, theme, settings, run, notify, home, appHome, checking, props,
  nextCommand, readTextFile, openOverlay, closeOverlay, window as appWindow,
} from "herdr";

// The VM's serial console is the terminal `vm/vm.sh run` runs in, opened as a split beside the
// focused pane. vm.sh labels that terminal balaur.vm=console, which is how the cockpit finds it,
// wherever it is moved and however QEMU was started there.
const NAME = "balaur-vm";
// Below this the disk holds nothing: a fresh qcow2 is a few hundred KB.
const INSTALLED = 64 * 1024 * 1024;
const SHOTS = "data/balaur-cockpit"; // under appHome(): image() reads from there

const alpha = (c, aa) => (/^#[0-9a-f]{6}$/i.test(c ?? "") ? c + aa : c);
const size = (bytes) => bytes >= 1 << 30 ? `${(bytes / (1 << 30)).toFixed(1)}G` : `${Math.round(bytes / (1 << 20))}M`;

// What the VM is doing, from what the cockpit can see:
//   consoleOpen  the console terminal exists (QEMU runs in it, or its shell is left after QEMU quit)
//   qmp          QEMU answers on its control socket
//   ssh          the guest's sshd answers through the forwarded port
//   seen         ssh has answered at least once since the console opened
// Returns "off", "boot", "up", "outside" or "fault"; the lamps, the power button and the
// status line all follow it.
function vmState({ consoleOpen, qmp, ssh, seen }) {
  // No QEMU means off, even when the console is still open: after QEMU exits, the console is
  // the shell it leaves behind. "off" is what brings BOOT back, and boot() replaces that shell.
  if (!qmp) return "off";
  // QEMU answers, but no console of ours runs it: vm/vm.sh was started by hand elsewhere.
  if (!consoleOpen) return "outside";
  if (ssh) return "up";
  // sshd answered before and has gone quiet while QEMU still runs: the guest is rebooting or
  // hung. These facts can't tell the two apart, so blink red and let the person look.
  return seen ? "fault" : "boot";
}

export default class Cockpit extends View {
  init(_props, cx) {
    this.root = props()?.root ?? `${home()}/Projects/balaur-os`;
    this.view = props()?.view ?? "dash";
    this.vm = `${this.root}/vm/vm.sh`;
    this.r = { loaded: false, qmp: false, ssh: false, iso: false, disk: -1, snaps: 0, last: "", open: 0, dirty: 0, branch: "" };
    this.seen = false;
    this.busy = null; // "snap", "stop": one VM action at a time
    this.tick = 0;
    if (checking()) return;

    if (this.view === "display") {
      this.live = false;
      this.take(cx);
      cx.timer.every(1500, (cx) => { if (this.live && appWindow()?.visible) this.take(cx); });
      return;
    }
    if (this.view === "plan") {
      this.readPlan(cx);
      cx.timer.every(5000, (cx) => { if (appWindow()?.visible) this.readPlan(cx); });
      return;
    }

    this.probe(cx, true);
    cx.timer.every(3000, (cx) => {
      if (!appWindow()?.visible) return;
      this.tick += 1;
      this.probe(cx, this.tick % 4 === 0);
    });
    cx.spawn(async (cx) => {
      for (;;) {
        const command = await nextCommand();
        if (command === "vm") this.power();
        if (command === "stop") this.stop(cx, false);
        if (command === "snap") this.snap(cx);
        if (command === "shot") this.display();
        if (command === "plan") this.plan();
        cx.notify();
      }
    });
  }

  async close() {
    if (this.view === "display" && this.file) await exec("rm", ["-f", this.file]);
  }

  // ---- data

  probe(cx, slow) {
    if (this.probing) return;
    this.probing = true;
    cx.spawn(async (cx) => {
      try {
        const out = await exec("bash", [`${appHome()}/mods/balaur-cockpit/probe.sh`, this.root, ...(slow ? ["slow"] : [])], { timeout: 10000 });
        for (const line of out.stdout.split("\n")) {
          const f = line.split(" ");
          if (f[0] === "qmp" || f[0] === "ssh" || f[0] === "iso") this.r[f[0]] = f[1] === "1";
          else if (f[0] === "disk") this.r.disk = Number(f[1]) || -1;
          else if (f[0] === "snaps") { this.r.snaps = Number(f[1]) || 0; this.r.last = f[2] ?? ""; }
          else if (f[0] === "plan") this.r.open = Number(f[1]) || 0;
          else if (f[0] === "git") { this.r.dirty = Number(f[1]) || 0; this.r.branch = f[2] ?? ""; }
        }
        if (slow) this.r.loaded = true;
        if (this.r.ssh) this.seen = true;
        if (!this.terminal() && !this.r.qmp) this.seen = false;
      } catch (_error) {
        // A failed probe keeps the last reading; the next tick tries again.
      } finally {
        this.probing = false;
        cx.notify();
      }
    });
  }

  // The console: the live terminal vm.sh labelled. After QEMU quits it stays, as a shell.
  terminal() {
    return terminals().find((t) => t.state === "live" && t.labels?.["balaur.vm"] === "console");
  }

  state() {
    return vmState({ consoleOpen: Boolean(this.terminal()), qmp: this.r.qmp, ssh: this.r.ssh, seen: this.seen });
  }

  // ---- actions

  // Show the console: focus its pane, or give it one beside the focused pane.
  console() {
    const t = this.terminal();
    if (!t) return false;
    if (panes().some((p) => p.terminal === t.address)) run("pane.focus", { terminal: t.address });
    else run("terminal.keep", { terminal: t.address, place: "right" });
    return true;
  }

  // The palette's "boot the VM, or show its console": it never stops anything.
  power() {
    if (this.state() === "off") return this.boot();
    if (!this.console()) {
      notify({ title: "The VM runs outside Herdr", body: "It was started by hand in another terminal, so there is no console to show here.", level: "info" });
    }
  }

  boot() {
    const t = this.terminal();
    if (t && this.r.qmp) return this.console();
    // A console whose QEMU has quit is just a shell now, maybe in use: unlabel it, keep it.
    if (t) hc(["label", t.address, "balaur.vm="]);
    if (this.r.disk < INSTALLED && !this.r.iso) {
      notify({
        title: "Nothing to boot yet",
        body: "The disk is empty and there is no installer. Download Alpine's standard x86_64 ISO, check its sha256, and save it as vm/alpine.iso.",
        level: "warning",
      });
      return;
    }
    run("terminal.open", { argv: [this.vm, "run"], folder: this.root, place: "right", name: NAME });
    this.seen = false;
  }

  // One vm.sh action, reported by a toast when it fails. `quiet` skips the success toast.
  act(cx, busy, args, title, quiet) {
    if (this.busy) return;
    this.busy = busy;
    cx.notify();
    cx.spawn(async (cx) => {
      try {
        const r = await exec(this.vm, args, { timeout: 600000 });
        const said = (r.code === 0 ? r.stdout : r.stderr || r.stdout).trim().split("\n").pop();
        if (r.code !== 0) notify({ title: `${title} failed`, body: said || `vm.sh exited ${r.code}`, level: "error" });
        else if (!quiet) notify({ title, body: said, level: "info" });
      } catch (error) {
        notify({ title: `${title} failed`, body: String(error?.message ?? error), level: "error" });
      } finally {
        this.busy = null;
        this.probe(cx, true);
      }
    });
  }

  stop(cx, hard) {
    if (!this.r.qmp) return;
    this.act(cx, "stop", [hard ? "kill" : "stop"], hard ? "Pulling the plug" : "Power button", true);
  }

  snap(cx) {
    if (!this.r.qmp) {
      notify({ title: "The VM is off", body: "Snapshots here are of a running VM (disk and memory). Boot it first.", level: "info" });
      return;
    }
    this.act(cx, "snap", ["snap"], "Snapshot");
  }

  display() {
    openOverlay({ mod: "balaur-cockpit", props: { view: "display", root: this.root }, kind: "window", key: "balaur-display", width: 820, height: 560 });
  }

  plan() {
    run("pane.split", { direction: "right", mod: "balaur-cockpit", props: { view: "plan", root: this.root } });
  }

  // ---- display view: the VM's screen as QEMU's screendump writes it

  take(cx) {
    if (this.taking) return;
    this.taking = true;
    cx.spawn(async (cx) => {
      const file = `${appHome()}/${SHOTS}/display-${Date.now()}.png`;
      try {
        const r = await exec(this.vm, ["shot", file], { timeout: 10000 });
        if (r.code === 0) {
          const old = this.file;
          this.file = file;
          this.error = null;
          if (old) await exec("rm", ["-f", old]);
        } else {
          this.error = r.stderr.trim() || "The VM did not answer";
        }
      } catch (error) {
        this.error = String(error?.message ?? error);
      } finally {
        this.taking = false;
        cx.notify();
      }
    });
  }

  displayView(t) {
    const button = (id, label, on, action) => div().id(id).px(8).h(20).flex().items_center().rounded(5)
      .text_size(11).text_color(on ? t.accent : t.muted).hover((s) => s.bg(t.hover))
      .on_mouse_down("left", (_e, cx) => cx.stop_propagation())
      .on_click((_e, cx) => { action(cx); cx.notify(); })
      .child(label);
    const rel = this.file ? this.file.slice(appHome().length + 1) : null;
    return v_flex().size_full().bg(t.background)
      .child(h_flex().h(28).px(10).gap(4).items_center().bg(t.chrome).border_b(1).border_color(t.border)
        .child(div().flex_1().text_size(12).font_semibold().text_color(t.foreground).child("VM display"))
        .child(button("refresh", "Refresh", false, (cx) => this.take(cx)))
        .child(button("live", this.live ? "Live ●" : "Live ○", this.live, () => { this.live = !this.live; }))
        .child(button("close", "Close", false, () => closeOverlay(props()?.overlay))))
      .child(div().flex_1().min_h(0).flex().items_center().justify_center()
        .child(rel && !this.error
          ? image(rel).size_full()
          : div().text_size(12).text_color(t.muted).child(this.error ?? "Reading the display…")));
  }

  // ---- plan view

  readPlan(cx) {
    cx.spawn(async (cx) => {
      const text = await readTextFile(`${this.root}/PLAN.md`).catch(() => null);
      if (text !== this.planText) { this.planText = text; cx.notify(); }
    });
  }

  planView(t) {
    return div().size_full().bg(t.background).p(16).overflow_y_scrollbar()
      .child(this.planText == null
        ? div().text_color(t.muted).child("Reading PLAN.md…")
        : TextView.markdown("plan", this.planText).selectable(true));
  }

  // ---- dash

  caption(t, text) {
    return div().text_size(9.5).font_semibold().text_color(t.dim).child(text);
  }

  pod(t, id) {
    return h_flex().id(id).h(64).flex_none().items_center().gap(12).px(12).rounded(12)
      .bg(t.background).border(1).border_color(t.border);
  }

  lamp(id, t, code, state, note) {
    const tone = { on: t.ansi2, crank: t.ansi3, fault: t.ansi1 }[state];
    const lit = Boolean(tone);
    const tile = v_flex().id(id).w(44).h(30).flex_none().items_center().justify_center().rounded(7)
      .border(1).border_color(lit ? alpha(tone, "99") : t.border).bg(lit ? alpha(tone, "2b") : alpha(t.dim, "12"))
      .child(div().text_size(10).line_height("12px").font_semibold().text_color(lit ? tone : t.muted).child(code))
      .child(div().text_size(8).line_height("10px").text_color(lit ? alpha(tone, "cc") : t.dim).child(note));
    if (state === "crank") tile.loop("opacity", { from: 0.35, to: 1, period: 900 });
    if (state === "fault") tile.loop("opacity", { from: 0.15, to: 1, period: 520 });
    return tile;
  }

  chip(id, t, label, enabled, tip, action) {
    const tone = enabled ? t.accent : t.dim;
    return h_flex().id(id).h(20).px(8).items_center().rounded(10)
      .border(1).border_color(alpha(tone, "80")).bg(alpha(tone, "1a"))
      .text_size(9.5).font_semibold().text_color(tone)
      .when(enabled, (el) => el.hover((s) => s.bg(alpha(tone, "40"))))
      .tooltip(tip)
      .on_click((_e, cx) => { action(cx); cx.notify(); })
      .child(label);
  }

  vmPod(t, mono) {
    const r = this.r, state = this.state();
    const installed = r.disk >= INSTALLED;
    const words = {
      off: installed ? "off" : r.iso ? "off · ready to install from the ISO" : "off · put Alpine's ISO at vm/alpine.iso",
      boot: "booting · watch the console",
      up: "up · vm/vm.sh ssh",
      outside: "running outside Herdr (started by hand?)",
      fault: "sshd stopped answering · look at the console",
    };
    const tone = this.busy === "stop" ? t.ansi3 : state === "off" ? t.ansi2 : state === "fault" ? t.ansi1 : t.muted;
    const label = this.busy === "stop" ? "…" : state === "off" ? "BOOT" : "STOP";
    const button = h_flex().id("power").size(46).flex_none().rounded(23).items_center().justify_center()
      .border(2).border_color(alpha(tone, "aa")).bg(alpha(tone, "1f"))
      .text_size(10).font_semibold().text_color(tone)
      .hover((s) => s.bg(alpha(tone, "3d")))
      .tooltip(state === "off" ? "Boot the VM, its console in a split beside the focused pane" : "Click: press the power button (clean shutdown) · right-click: pull the plug")
      .on_click((_e, cx) => { state === "off" ? this.boot() : this.stop(cx, false); cx.notify(); })
      .on_mouse_down("right", (_e, cx) => { this.stop(cx, true); cx.notify(); })
      .child(label);

    const qemu = state === "fault" || state === "outside" ? "fault" : r.qmp ? "on" : state === "boot" ? "crank" : "off";
    const ssh = r.ssh ? "on" : state === "boot" ? "crank" : state === "fault" ? "fault" : "off";
    return this.pod(t, "vm-pod")
      .child(button)
      .child(v_flex().gap(4)
        .child(h_flex().gap(5)
          .child(this.lamp("l-qemu", t, "QEMU", qemu, r.qmp ? "qmp" : "—")
            .tooltip("QEMU answers on its QMP socket · click: show the console").on_click(() => this.console()))
          .child(this.lamp("l-ssh", t, "SSH", ssh, ":2222").tooltip("The guest's sshd answers on localhost:2222"))
          .child(this.lamp("l-iso", t, "ISO", r.iso ? "on" : "off", r.iso ? "attached" : "none")
            .tooltip("vm/alpine.iso: the installer, attached while the file is there"))
          .child(this.lamp("l-disk", t, "DISK", installed ? "on" : "off", r.disk < 0 ? "none" : size(Math.max(r.disk, 0)))
            .tooltip("vm/balaur.qcow2: what the disk really holds")))
        .child(div().font_family(mono).text_size(10.5).text_color(state === "fault" ? t.ansi1 : t.muted).truncate()
          .child(words[state] ?? state)));
  }

  snapPod(t) {
    const r = this.r;
    return this.pod(t, "snap-pod")
      .child(v_flex().gap(2).w(110)
        .child(this.caption(t, "SNAPSHOTS"))
        .child(h_flex().gap(6).items_baseline()
          .child(div().text_size(20).font_semibold().text_color(r.snaps ? t.foreground : t.dim).child(String(r.snaps)))
          .child(div().text_size(10).text_color(t.muted).truncate().child(r.last || "none yet"))))
      .child(v_flex().gap(4)
        .child(this.chip("snap", t, this.busy === "snap" ? "SAVING…" : "SNAP", r.qmp && !this.busy,
          "Save the running VM (disk, memory, devices). vm/vm.sh restore <name> goes back.", (cx) => this.snap(cx)))
        .child(this.chip("shot", t, "SHOT", r.qmp, "Show the VM's display in a window", () => this.display())));
  }

  planPod(t, mono) {
    const r = this.r;
    return this.pod(t, "plan-pod").flex_1().min_w(0)
      .tooltip("Click: read PLAN.md beside the terminal")
      .hover((s) => s.border_color(t.input))
      .on_click(() => this.plan())
      .child(v_flex().gap(3).min_w(0)
        .child(this.caption(t, "PLAN"))
        .child(div().text_size(12).text_color(r.open ? t.foreground : t.muted)
          .child(r.loaded ? `${r.open} open ${r.open === 1 ? "decision" : "decisions"}` : "reading…"))
        .child(h_flex().gap(10).font_family(mono).text_size(10.5)
          .child(div().text_color(t.accent).child(r.branch ? `⎇ ${r.branch}` : ""))
          .child(div().text_color(r.dirty ? t.ansi3 : t.dim).child(r.dirty ? `±${r.dirty}` : "clean"))));
  }

  render(cx) {
    const t = theme();
    if (this.view === "display") return this.displayView(t);
    if (this.view === "plan") return this.planView(t);
    const mono = settings()?.font_family ?? settings()?.font ?? "JetBrains Mono";
    return h_flex().id("cockpit").size_full().items_center().gap(10).px(10).bg(t.chrome)
      .child(this.vmPod(t, mono))
      .child(this.snapPod(t))
      .child(this.planPod(t, mono));
  }
}
