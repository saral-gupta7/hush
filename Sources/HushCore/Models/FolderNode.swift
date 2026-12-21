import Foundation

public struct FolderNode: Identifiable, Hashable, Sendable {
    public let id: String
    public let name: String
    public let path: String
    public var children: [FolderNode]
    public var noteCount: Int

    public init(name: String, path: String, children: [FolderNode] = [], noteCount: Int = 0) {
        self.id = path
        self.name = name
        self.path = path
        self.children = children
        self.noteCount = noteCount
    }

    public static func buildTree(from folderPaths: [String], notes: [Note]) -> [FolderNode] {
        var allPaths = Set(folderPaths.filter { !$0.isEmpty })
        for note in notes where !note.folderPath.isEmpty {
            let parts = note.folderPath.split(separator: "/")
            var running = ""
            for part in parts {
                running = running.isEmpty ? String(part) : "\(running)/\(part)"
                allPaths.insert(running)
            }
        }

        // Also ensure parent paths exist for explicitly empty folders
        for path in Array(allPaths) {
            let parts = path.split(separator: "/")
            var running = ""
            for part in parts {
                running = running.isEmpty ? String(part) : "\(running)/\(part)"
                allPaths.insert(running)
            }
        }

        var noteCountsByFolder: [String: Int] = [:]
        for note in notes where !note.folderPath.isEmpty {
            let parts = note.folderPath.split(separator: "/")
            var running = ""
            for part in parts {
                running = running.isEmpty ? String(part) : "\(running)/\(part)"
                noteCountsByFolder[running, default: 0] += 1
            }
        }

        func makeChildren(parent: String) -> [FolderNode] {
            let directChildren = allPaths.filter { path in
                if parent.isEmpty {
                    return !path.contains("/")
                }
                guard path.hasPrefix(parent + "/") else { return false }
                let remainder = path.dropFirst(parent.count + 1)
                return !remainder.contains("/")
            }.sorted { $0.localizedCaseInsensitiveCompare($1) == .orderedAscending }

            return directChildren.map { childPath in
                let name = (childPath as NSString).lastPathComponent
                return FolderNode(
                    name: name,
                    path: childPath,
                    children: makeChildren(parent: childPath),
                    noteCount: noteCountsByFolder[childPath, default: 0]
                )
            }
        }

        return makeChildren(parent: "")
    }
}
