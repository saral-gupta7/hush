cask "hush" do
  version "2.6.0"
  sha256 "e5565504650542a3a8bb5dd76a439fee1eff74af67b4c264f679c15a94b9bb7d"

  url "https://github.com/saral-gupta7/hush/releases/download/v#{version}/Hush.dmg",
      verified: "github.com/saral-gupta7/hush/"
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
