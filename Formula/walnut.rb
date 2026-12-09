class Walnut < Formula
  desc "A multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  url "file:///Users/aaravshah2975/walnut/.releases/walnut-v0.1.0.tar.gz"
  sha256 "0000000000000000000000000000000000000000000000000000000000000000"
  license "MIT"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args(path: "crates/walnut-tui")
    generate_completions_from_executable(bin/"walnut", "completions")
  end

  test do
    assert_match "0.1.0", shell_output("#{bin}/walnut --version")
    assert_match "Walnut", shell_output("#{bin}/walnut --help")
  end
end
