# balaur as its own distro ISO

*Deep research, 2026-12-18. Status: idea for later, nothing built yet.*

## Summary

The best path is to keep Fedora and turn balaur into a bootc (container-image) derivative. Start from quay.io/fedora/fedora-bootc, or for a smaller core build a custom base with `bootc-base-imagectl build-rootfs --manifest=minimal`, which is essentially bootc, systemd, kernel and dnf. Port packages.txt and the etc/ copy step into a Containerfile plus build.sh, as the ublue-os image-template does. Build the image in CI and publish it to a registry. Make install media with image-builder: today that is the `anaconda-iso` type, an offline installer with the image embedded; next is the experimental `bootc-generic-iso` live-ISO type. Installed machines then update with `bootc switch` / `bootc upgrade` instead of dnf runs. If you want to stay on plain dnf, kiwi-ng (the tool Fedora releng uses for its live ISOs) or a kickstart that runs install.sh are the conventional alternatives. There is no strong reason to switch base for minimalism or for the console: Fedora 45 made kmscon the default VT console, Fedora's bootc minimal set already includes kmscon, and kmscon upstream is now maintained at github.com/kmscon/kmscon (10.1.3 is current in Fedora 45, Arch Extra and Debian testing; Alpine has it only in edge/testing). To ship the ISO publicly as a "Fedora Remix", replace fedora-logos, fedora-release and fedora-release-notes with your own packages and add a prominent "not provided or supported by Fedora" notice that links to fedoraproject.org.

## Findings

### 1. (high, vote 3-0 (claims 8, 9, 10))

The bootc route fits balaur's model best. You write a Containerfile (FROM quay.io/fedora/fedora-bootc:44 or later) and a build.sh, where packages.txt becomes a `dnf5 install` and etc/ is copied into /. CI (build.yml) builds the image and pushes it to GHCR. Machines follow it with `bootc switch` / `bootc upgrade`, so updates arrive as image updates applied at reboot, not as dnf runs on the host. The ublue-os image-template is a ready starting point, but you must change its default Bazzite FROM line to plain fedora-bootc.

*Evidence:* The template README says build.sh 'is the best place to install new packages or make any other customization'. Its build.sh shows `cp -avf /ctx/system_files/. /`, `dnf5 install` and `systemctl enable`. build.yml publishes to GHCR, and `sudo bootc switch ghcr.io/<user>/<image>` queues the image for the next reboot. All votes were 3-0. Caveats: per-user symlinks into ~ cannot be made at build time (they need /etc/skel or a first-login/systemd-user step). /etc is a 3-way merge and /var persists, so this behaves differently from re-running an idempotent install.sh.

*Sources:* https://github.com/ublue-os/image-template

### 2. (high, vote 3-0 (claims 15, 16))

A smaller Fedora core is a supported route. `bootc-base-imagectl build-rootfs --manifest=minimal` produces a root that is effectively bootc, systemd, kernel and dnf plus hard dependencies, and you build it yourself in a builder stage, then COPY it into FROM scratch. It leaves out networking and SSH, so you add NetworkManager (or iwd), iwlwifi firmware and openssh-server yourself. Fedora's generic includes already pull in kmscon and systemd-resolved.

*Evidence:* Fedora docs: 'minimal: A quite small root content set, effectively bootc, systemd, kernel, dnf plus their hard dependencies'. The docs' example then runs `dnf -y install NetworkManager openssh-server` because these are 'not included in minimal'. The verifier read the upstream manifest and found kmscon in generic.yaml. RHEL documents the same procedure. The build needs elevated privileges.

*Sources:* https://doc.fedoraproject.org/ar/bootc/building-custom-base, https://docs.fedoraproject.org/ar/bootc/building-from-scratch/, gitlab.com/fedora/bootc/base-images (minimal/manifest.yaml, fedora-includes/generic.yaml)

### 3. (high, vote 3-0 (claims 11, 12, 13, 14))

For an installable ISO from the bootc image, the mature option is image-builder's `anaconda-iso` type (formerly bootc-image-builder). It gives a stock-like Anaconda installer with the container image embedded, so it can install offline from USB. The template's build-disk.yml already builds qcow2 and anaconda-iso by default, and raw is also available. Fedora documents three bare-metal install paths: stock Anaconda ISO/PXE over the network, a bootc-image-builder ISO, or `bootc install` straight from the container. A kickstart can install the image with `ostreecontainer --url ...`, or the newer F43+ `bootc` verb, and has no %packages section.

*Evidence:* Fedora bootc docs: 'your container image content is embedded in the ISO. This means that there is no need to access the network during installation.' The docs list 'Three main options'. pykickstart still marks ostreecontainer as Experimental.

*Sources:* https://docs.fedoraproject.org/fr/bootc/bare-metal, https://github.com/ublue-os/image-template, https://pykickstart.readthedocs.io

### 4. (high, vote 3-0 (claims 0, 13))

bootc-image-builder is no longer a separate tool. Its code has merged into osbuild/image-builder, a multicall binary that also runs as `bootc-image-builder` for compatibility. The quay.io/centos-bootc/bootc-image-builder container is a transition shim meant to be retired, so new workflows should call image-builder directly, installed on the host or via ghcr.io/osbuild/image-builder-cli.

*Evidence:* The old repo's README says 'The sources for bootc-image-builder are now located in the osbuild/image-builder repository.' Its Containerfile builds from fedora:44 and copies image-builder to /usr/bin/bootc-image-builder. osbuild.org also shows a deprecation notice.

*Sources:* https://github.com/osbuild/bootc-image-builder, https://github.com/osbuild/image-builder

### 5. (medium, vote 3-0 (claims 5, 6); 2-1 (claim 7))

The classic bootc ISO path is fragile by its own designer's account, and a container-native replacement is still experimental. Ondřej Budai (Image Builder, Red Hat) calls the anaconda-based (bootc-)image-builder ISOs 'very opinionated', 'fragile' and having 'almost no customizations'. His Container-native ISO Contract v0.1.0 and the `bootc-generic-iso` type make the container itself the source of truth for a live ISO: a dmsquash-live squashfs, El Torito hybrid, shim and GRUB2, x86_64 only, with label and GRUB entries set in /usr/lib/bootc-image-builder/iso.yaml. On the host it needs only `podman build` plus `image-builder build --bootc-ref ... bootc-generic-iso`, but the Containerfile must add dracut-live, livesys-scripts, grub2-efi-x64-cdboot, xorriso and isomd5sum, and regenerate the initramfs.

*Evidence:* FOSDEM 2026 slides 4 and 7-11. The upstream is a personal 'experiment' repo, the type name is still under discussion, and it needs a recent or patched image-builder. One verifier voted against the 'two commands' framing as oversimplified (2-1). The output is a live ISO, not an installer.

*Sources:* https://fosdem.org/2026/events/attachments/8MUFCA-building_isos_from_oci_containers/slides/267410/slides-ex_9n7vkn8.pdf, https://github.com/ondrejbudai/bootc-isos

### 6. (high, vote 3-0 (claims 3, 4))

If you prefer a classic, dnf-managed (non-ostree) derivative, kiwi-ng is first-class on Fedora. Fedora releng composes many release images, including the live ISOs, from KIWI descriptions. Its kiwi-descriptions repo builds locally on stable Fedora with packaged kiwi (kiwi-cli 11.1.31 on F45) and one `sudo ./kiwi-build --kiwi-file=Fedora.kiwi --image-type=... --image-profile=...` command. KIWI is not Fedora's only builder: osbuild/image-builder makes IoT, Minimal and some other artifacts, and KIWI does not do ostree/bootc.

*Evidence:* The releng README states its purpose and gives the exact commands. The verifier confirmed the package versions on an F45 host and corrected the 'the tool' wording to 'one of the tools'.

*Sources:* https://forge.fedoraproject.org/releng/kiwi-descriptions

### 7. (high, vote 3-0 (claims 1, 2))

Image-builder is becoming Fedora's standard ISO tool, and lorax/livemedia-creator is on its way out for official media. The accepted F46 Change ModernizeBootISO moves boot.iso production from lorax to image-builder so that users and remixers can build customized boot.isos matching the official ones. You can already try `sudo image-builder build everything-network-installer`, though the page says upstream changes are still pending.

*Evidence:* The page is tagged ChangeAcceptedF46 and SystemWideChange (FESCo #3528), owned by Simon de Vlieger and Neal Gompa. It is accepted but not yet shipped, since F46 is unreleased.

*Sources:* https://fedoraproject.org/wiki/Changes/ModernizeBootISO

### 8. (high, vote 3-0 (claims 17-23))

kmscon is a safe bet on Fedora and is maintained across distros. Fedora 45 shipped kmscon as the default VT console: autovt@ points to kmsconvt@, it is installed on non-graphical systems too, fbcon stays for early boot and the encryption prompt, and the unit has OnFailure=getty. Upstream has moved from Aetf's personal fork back to github.com/kmscon/kmscon, maintained there since 2025. Version 10.1.3 is current in Fedora 45, Arch Extra (built 2026-12-18) and Debian testing/unstable (migrated 2026-12-17). Alpine has only 10.0.0 in edge/testing, in no stable branch.

*Evidence:* The Fedora change is ChangeAcceptedF45 (FESCo #3513), owned by Jocelyn Falempe (Red Hat). The local host runs kmscon-10.1.3-3.fc45 with a getty fallback in the unit. Arch's JSON shows 10.1.3-1 with no out-of-date flag. The Debian tracker shows frequent uploads. A Red Hat bug reports kmscon lockups on F45 VTs.

*Sources:* https://fedoraproject.org/wiki/Changes/UseKmsconVTConsole, https://archlinux.org/packages/extra/x86_64/kmscon/, https://tracker.debian.org/pkg/kmscon, https://pkgs.alpinelinux.org/package/edge/testing/x86/kmscon, https://github.com/kmscon/kmscon

### 9. (high, vote 3-0 (claim 24))

You may redistribute a derivative ISO as a 'Fedora Remix' only under conditions. You must remove fedora-logos, fedora-release and fedora-release-notes (you may replace them with your own unbranded packages). You must prominently state that the software is not provided or supported by the Fedora Project and link to https://fedoraproject.org/. Your own brand must be more prominent, with no implied endorsement. Shipping under your own name ('balaur') with the Fedora packages swapped out is the clean option.

*Evidence:* The verbatim guideline text was confirmed in the official legal docs repo. The claim lists necessary conditions, not all of them: the Secondary Marks section adds brand-prominence and no-endorsement rules.

*Sources:* https://docs.fedoraproject.org/en-US/legal/trademarks/, gitlab.com/fedora/legal/fedora-legal-docs (trademarks.adoc)

## Caveats

Coverage is uneven. No claims survived verification for the other bases (NixOS declarative ISOs, Void, Chimera, Arch or Debian minimal footprints, postmarketOS), for measured image sizes, for kmscon alternatives (fbterm, yaft, foot under cage) and their Unicode/truecolor/mouse/OSC 52 limits, or for Secure Boot details beyond the container-native ISO using shim and GRUB2. The recommendation to stay on Fedora therefore rests on kmscon being the F45 default and well maintained, and on the tooling evidence, not on a measured comparison with other distros. The ISO tooling is moving fast. bootc-generic-iso is a v0.1.0 experiment, image-builder's ISO types and names may change, ModernizeBootISO is accepted for F46 but not shipped, and ostreecontainer is still marked experimental in kickstart. Several Fedora docs pages were behind Anubis bot protection, so verifiers used the GitLab/forge source files or search snippets instead. Balaur-specific porting issues are not covered by sources: building llama.cpp with Vulkan inside the image, per-user symlinks and systemd user services on an image-based system, and /etc 3-way-merge semantics compared with install.sh's copy step. The bootc model also gives up the 'edit repo, run ./install.sh, done' loop in favour of build, push, upgrade and reboot.

## Open questions

- How large is a bootc 'minimal' build plus balaur's ~37 packages (and Vulkan, chromium and cage) compared with today's Fedora minimal install, and does the minimal manifest really save meaningful space once firmware and Mesa are added?
- How should the repo stay the single source of truth across both modes? For example: one Containerfile that runs install.sh's system half at build time, plus a first-login user unit for the dotfile symlinks. And can balaur-status drift detection work against an image-based system?
- How do kmscon alternatives (fbterm, yaft, foot under cage) compare on truecolor, mouse, Unicode/fonts and OSC 52, and has kmscon 10.x added any of the features noted as missing (ligatures, OSC 52, colour emoji)?
- For Secure Boot on a self-built bootc image or kiwi ISO, is Fedora's signed shim, GRUB and kernel enough as long as no custom kernel modules are added, and what changes if llama.cpp or GPU drivers need out-of-tree modules?
