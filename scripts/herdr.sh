#!/usr/bin/env bash
# Install the Balaur OS cockpit (herdr/) into the Herdr app on this machine. Copied from
# ~/Projects/amovio/scripts/herdr.sh, which follows the same layout-per-project pattern.
#   scripts/herdr.sh install [--force]   copy the mods, build the layouts, check the mods
#   scripts/herdr.sh uninstall           remove the mods and the layouts installed from here
#   scripts/herdr.sh status              say whether the installed copies match herdr/
# herdr/ is the source. The app gets a copy of each mod, because it does not reload a mod
# through a symlink: after editing herdr/mods/, run install again and the running app
# reloads it. Each herdr/layouts/<name>.json is built from Herdr's current main layout plus
# its blocks; when herdr-router is installed, by herdr-router, which adds its router and
# grouped sidebar (see herdr/README.md). The app owns layout files, so an existing one that differs is kept
# unless --force; after a Herdr update, --force rebuilds.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
app="${HERDR_APP_HOME:-$HOME/.config/herdr-app}"
main="$app/layouts/main.json"
app_files="gpui-kit.d.ts herdr.d.ts jsconfig.json" # written into every mod folder by the app

mods() { for d in "$root"/herdr/mods/*/; do basename "$d"; done; }
specs() { for f in "$root"/herdr/layouts/*.json; do basename "$f" .json; done; }

# herdr-router (a sibling repo, or $HERDR_ROUTER) builds layouts with its router and grouped
# sidebar. Without it: Herdr's main under a column, then the spec's `below` blocks.
router_dir="${HERDR_ROUTER:-$root/../herdr-router}"
router_dir="$(cd "$router_dir" 2>/dev/null && pwd || echo "$router_dir")"
router="$router_dir/install.sh"
use_router() { [[ -x "$router" && -d "$app/mods/layout-router" ]]; }
# The builder install uses now, and why when it is the plain one.
builder() {
  if use_router; then echo "herdr-router ($router_dir)"
  elif [[ -x "$router" ]]; then echo "plain: herdr-router is at $router_dir but not installed (run its ./install.sh install)"
  else echo "plain: herdr-router not found at $router_dir (clone it there, or set HERDR_ROUTER)"; fi
}
# The builder that made an installed layout: herdr-router's holds the router block.
built_by() { jq -e 'any(.. | objects; .content?.mod? == "layout-router")' "$1" >/dev/null 2>&1 && echo herdr-router || echo plain; }
build() { # <title> <spec file>
  local spec; spec="$(sed "s#__WORKSPACE__#$root#g" "$2")"
  if use_router; then "$router" build "$1" <(printf '%s\n' "$spec"); return; fi
  jq --arg title "$1" --slurpfile spec <(printf '%s\n' "$spec") '
    ["gap", "divider", "padding", "corners", "resizable"] as $own
    | ({id: "upper", type: .type, children: .children} + with_entries(select(.key | IN($own[])))) as $upper
    | with_entries(select(.key | IN(["id", "type", "children"][], $own[]) | not))
    + {id: "root", type: "column", resizable: false, title: ($spec[0].title // $title),
       children: ([$upper] + ($spec[0].below // []))}
  ' "$main"
}
layout() { build "$1" "$root/herdr/layouts/$1.json"; }

same_mod() {
  [[ -d "$app/mods/$1" && ! -L "$app/mods/$1" ]] || return 1
  diff -rq -x gpui-kit.d.ts -x herdr.d.ts -x jsconfig.json "$root/herdr/mods/$1" "$app/mods/$1" >/dev/null
}
need_app() {
  [[ -f "$main" ]] || { echo "Herdr's folder $app was not found; start the Herdr app once first" >&2; exit 1; }
  command -v jq >/dev/null || { echo "jq is needed to build the layouts" >&2; exit 1; }
}

case "${1:-}" in
  install)
    need_app
    for m in $(mods); do
      src="$root/herdr/mods/$m"; dst="$app/mods/$m"
      if same_mod "$m"; then printf 'mod      %-16s up to date\n' "$m"; continue; fi
      [[ ! -L "$dst" ]] || rm "$dst"
      mkdir -p "$dst"
      for f in "$dst"/*; do # drop files that left the source, keep the app's own
        [[ -e "$f" ]] || continue; name="$(basename "$f")"
        [[ -e "$src/$name" || " $app_files " == *" $name "* ]] || rm -r "$f"
      done
      cp -R "$src/." "$dst/"; printf 'mod      %-16s copied\n' "$m"
    done
    echo "builder  $(builder)"
    for l in $(specs); do
      dst="$app/layouts/$l.json"
      if [[ ! -f "$dst" || "${2:-}" == --force ]]; then layout "$l" > "$dst"; printf 'layout   %-16s written\n' "$l"
      elif layout "$l" | cmp -s - "$dst"; then printf 'layout   %-16s up to date\n' "$l"
      else printf 'layout   %-16s kept (it differs from what herdr/ builds; --force replaces it)\n' "$l"; fi
    done
    if command -v herdr-app >/dev/null; then for m in $(mods); do herdr-app check "$app/mods/$m"; done; fi
    if use_router; then echo "Focus a terminal under $root and the balaur-os layout shows."
    else echo "Switch to it with Ctrl+Shift+L. To have it show by itself in Balaur OS terminals, install herdr-router and run this again with --force."; fi ;;
  uninstall)
    for m in $(mods); do
      if [[ -L "$app/mods/$m" ]]; then rm "$app/mods/$m"; echo "mod      $m removed"
      elif [[ -d "$app/mods/$m" ]]; then rm -r "$app/mods/$m"; echo "mod      $m removed"; fi
    done
    for l in $(specs); do
      if [[ -f "$app/layouts/$l.json" ]]; then rm "$app/layouts/$l.json"; echo "layout   $l removed"; fi
    done ;;
  status)
    need_app
    for m in $(mods); do
      same_mod "$m" && printf 'mod      %-16s up to date\n' "$m" || printf 'mod      %-16s differs from herdr/mods (run install)\n' "$m"
    done
    echo "builder  $(builder)"
    now="$(use_router && echo herdr-router || echo plain)"
    for l in $(specs); do
      dst="$app/layouts/$l.json"
      if [[ ! -f "$dst" ]]; then printf 'layout   %-16s missing\n' "$l"; continue; fi
      by="$(built_by "$dst")"
      if layout "$l" | cmp -s - "$dst"; then printf 'layout   %-16s up to date (%s build)\n' "$l" "$by"
      elif [[ "$by" != "$now" ]]; then printf 'layout   %-16s is a %s build, but install would make a %s one: install --force\n' "$l" "$by" "$now"
      else printf 'layout   %-16s differs (%s build; edited in the app, or Herdr updated main: install --force)\n' "$l" "$by"; fi
    done ;;
  *) sed -n '2,12p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 2 ;;
esac
