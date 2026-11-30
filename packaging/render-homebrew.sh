#!/bin/bash
set -euo pipefail

version=$1
tag=$2
checksum=$3
if [[ ! $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ || $tag != "v$version" || ! $checksum =~ ^[0-9a-f]{64}$ ]]; then
    echo "expected a stable vX.Y.Z release and a SHA-256 checksum" >&2
    exit 1
fi

cat >dist/frameguin.rb <<EOF
cask "frameguin" do
  version "$version"
  sha256 "$checksum"

  url "https://github.com/valeronm/frameguin/releases/download/v#{version}/frameguin-#{version}-x86_64-linux.tar.xz"
  name "Frameguin"
  desc "Hardware settings and readings for Framework laptops"
  homepage "https://github.com/valeronm/frameguin"

  depends_on arch: :x86_64
  depends_on :linux

  # Run the installer with the host's tools and the standard system prefix.
  installer script: {
    executable: "/usr/bin/env",
    args:       ["-i", "PATH=/usr/sbin:/usr/bin:/sbin:/bin",
                 "#{staged_path}/frameguin-#{version}-x86_64-linux/install.sh"],
    sudo:       true,
  }

  # Homebrew also runs this during upgrades. Keep the saved settings. The
  # tarball's own uninstaller may already have removed the script, and
  # Homebrew fails on a missing one.
  uninstall script: {
    executable: "/bin/sh",
    args:       ["-c",
                 "[ ! -e \"\$1\" ] || exec env -i PATH=/usr/sbin:/usr/bin:/sbin:/bin \"\$1\" --keep-state",
                 "sh", "/usr/local/libexec/frameguin-uninstall.sh"],
    sudo:       true,
  }
end
EOF
