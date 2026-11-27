// Prints the CGWindowID of kitty's frontmost on-screen window (for screencapture -l).
// Optional argument: only match windows with this exact title.
import CoreGraphics
import Foundation

let titleFilter = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : nil
let opts = CGWindowListOption(arrayLiteral: .optionOnScreenOnly, .excludeDesktopElements)
if let list = CGWindowListCopyWindowInfo(opts, kCGNullWindowID) as? [[String: Any]] {
    for w in list {
        if let owner = w[kCGWindowOwnerName as String] as? String, owner == "kitty",
           let layer = w[kCGWindowLayer as String] as? Int, layer == 0,
           let num = w[kCGWindowNumber as String] as? Int {
            if let filter = titleFilter {
                let title = w[kCGWindowName as String] as? String ?? ""
                if title != filter { continue }
            }
            print(num)
            exit(0)
        }
    }
}
exit(1)
