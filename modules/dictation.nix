# Speech to text into the focused window: Super+v or the mouse's forward button starts and stops it, and the text is
# typed there. Whisper runs here, on the graphics chip; no sound leaves the machine. The bar shows the microphone.
{
  nixos.pc =
    { pkgs, ... }:
    {
      environment.systemPackages = [ pkgs.voxtype-vulkan ];
    };

  home.pc =
    { lib, pkgs, ... }:
    let
      config = (pkgs.formats.toml { }).generate "voxtype.toml" {
        state_file = "auto"; # for the keys and the bar
        hotkey.enabled = false; # niri has the keys; its own would need to read every keyboard
        audio = {
          device = "default";
          sample_rate = 16000;
          max_duration_secs = 300;
        };
        whisper = {
          model = "${pkgs.fetchurl {
            url = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin";
            hash = "sha256-OUIhcJzVrR9AxG5gMcphvOiJMebgiMGIKUxtWlX/p+I=";
          }}";
          language = "en"; # the model knows Romanian too: "ro"
          translate = false;
          initial_prompt = "Claude Code, NixOS, nix flake, niri, barec, git commit, systemd, SSH.";
        };
        # Whisper invents words when it hears none.
        vad = {
          enabled = true;
          backend = "energy";
        };
        osd.enabled = false; # the bar shows it
        output = {
          mode = "type"; # without Enter: read it first
          fallback_to_clipboard = true;
          notification = {
            on_transcription = false;
            on_no_speech = false;
          };
        };
      };
    in
    {
      xdg.configFile."voxtype/config.toml".source = config;
      systemd.user.services.voxtype = {
        Unit = {
          Description = "Speech to text";
          PartOf = [ "niri.service" ];
          After = [
            "niri.service"
            "pipewire.service"
          ];
          X-Restart-Triggers = [ "${config}" ];
        };
        Service = {
          ExecStart = "${lib.getExe pkgs.voxtype-vulkan} daemon";
          Restart = "on-failure";
          RestartSec = 5;
        };
        Install.WantedBy = [ "niri.service" ];
      };
    };
}
