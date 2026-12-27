cask "frameguin" do
  version "0.7.0"
  sha256 "17916ad59aa6fd985048951c6127efdee6f44c7731b8409060265e278c5bfba6"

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
                 "[ ! -e \"$1\" ] || exec env -i PATH=/usr/sbin:/usr/bin:/sbin:/bin \"$1\" --keep-state",
                 "sh", "/usr/local/libexec/frameguin-uninstall.sh"],
    sudo:       true,
  }
end
