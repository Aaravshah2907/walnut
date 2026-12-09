class Walnut < Formula
  desc "A multi-currency expense tracker with a terminal UI, built in Rust"
  homepage "https://github.com/Aaravshah2907/walnut"
  url "https://github.com/Aaravshah2907/walnut/archive/refs/tags/v0.1.2.tar.gz"
  sha256 "0c2bd000912a8992158638b77980e1409143d74b93d2fe409f247b1f54bcda0c"
  license "MIT"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args(path: "crates/walnut-tui")
    pkgshare.install "setup.sh"
    generate_completions_from_executable(bin/"walnut", "completions")
  end

  test do
    assert_match "0.1.2", shell_output("#{bin}/walnut --version")
    assert_match "Walnut", shell_output("#{bin}/walnut --help")
    assert_predicate pkgshare/"setup.sh", :exist?
  end
end
