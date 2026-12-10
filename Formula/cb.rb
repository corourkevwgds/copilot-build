class Cb < Formula
  desc "Copilot Build: full-screen terminal coding agent powered by GitHub Copilot"
  homepage "https://github.com/corourkevwgds/copilot-build"
  license "Apache-2.0"
  head "https://github.com/corourkevwgds/copilot-build.git", branch: "main"

  depends_on "protobuf" => :build
  depends_on "rust" => :build

  def install
    ENV["PROTOC"] = Formula["protobuf"].opt_bin/"protoc"
    system "cargo", "install", "--locked", "--path", "crates/codegen/xai-grok-pager-bin", "--root", prefix
    pkgshare.install "LICENSE", "THIRD-PARTY-NOTICES"
  end

  def caveats
    <<~EOS
      cb uses your GitHub Copilot subscription through the official Copilot CLI:
        brew install --cask copilot-cli
        copilot login
      Then run `cb` in any project directory.
    EOS
  end

  test do
    assert_match "cb", shell_output("#{bin}/cb --help")
  end
end
