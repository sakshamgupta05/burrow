# Homebrew formula stub for Burrow (HTTP-to-AMQP bridge).
# This is a placeholder for a tap; not a full working formula.
# To use: add this tap and install the burrow binary, then run `burrow install`
# as a post-install step to install the daemon (launchd on macOS, systemd on Linux).

class Burrow < Formula
  desc "HTTP-to-AMQP bridge daemon for publishing to RabbitMQ via Postman or any HTTP client"
  homepage "https://github.com/your-org/burrow"
  url "https://github.com/your-org/burrow/archive/refs/tags/v0.1.0.tar.gz"
  sha256 "placeholder"
  license "MIT"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args(path: ".")
  end

  def post_install
    # Install daemon (launchd on macOS, systemd on Linux)
    system bin/"burrow", "install"
  end

  test do
    assert_match "burrow", shell_output("#{bin}/burrow --help")
  end
end
