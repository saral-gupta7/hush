cask "hush" do
  version "2.11.0"
  sha256 "53be6b33342325db85c171e4843000ee8c70211833a6b5ae012067ce4a83be18"

  url "https://github.com/saral-gupta7/hush/releases/download/v#{version}/Hush.dmg"
  name "Hush"
  desc "Keyboard-first Markdown notebook with Vim built in"
  homepage "https://hush.srlgpta.xyz/"

  livecheck do
    url "https://hush.srlgpta.xyz/latest.json"
    strategy :json do |json|
      json["version"]
    end
  end

  auto_updates true
  depends_on macos: :sequoia

  app "Hush.app"

  zap trash: [
    "~/Library/Application Support/Hush",
    "~/Library/Saved Application State/xyz.srlgpta.hush.savedState",
  ]

  caveats <<~EOS
    Hush isn't notarized by Apple yet, so macOS stops it the first time.
    Open it once and close the message. Then, in System Settings, under
    Privacy & Security, choose Open Anyway.

    Your notes are never touched by uninstalling, even with --zap.
  EOS
end
