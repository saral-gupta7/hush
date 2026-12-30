cask "hush" do
  version "2.14.0"
  sha256 "da4be8f475c5755a862c977905200e2118d6a6468673ed5e6b101b23ad0a9f4e"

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
