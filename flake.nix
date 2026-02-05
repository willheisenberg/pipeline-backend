{
  description = "The core of Pipeline, a YouTube and PeerTube client for GTK";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs, ... }@inputs:
  let 
    system = "x86_64-linux";
    pkgs = import nixpkgs { inherit system; };
  in
  {
    devShells.${system}.default =
      pkgs.mkShell {
        nativeBuildInputs = with pkgs; [ openssl pkg-config clippy cargo gcc openapi-generator-cli yt-dlp ];
      };
    formatter = pkgs.nixpkgs-fmt;
  };
}
