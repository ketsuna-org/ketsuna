{ pkgs, lib, config, inputs, ... }:

{
  packages = [
    pkgs.git
    pkgs.bashInteractive
    pkgs.sqlite
  ];

  languages = {
    rust.enable = true;
    javascript = {
      enable = true;
      npm.enable = true;
      bun.enable = true;
    };
  };
}
