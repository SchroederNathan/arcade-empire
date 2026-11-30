#if os(macOS)
import AppKit
#else
import UIKit
#endif

#if os(iOS)
private final class SavedScrollFlags {
    let delaysContentTouches: Bool
    let isScrollEnabled: Bool
    let canCancelContentTouches: Bool
    init(_ scrollView: UIScrollView) {
        self.delaysContentTouches = scrollView.delaysContentTouches
        self.isScrollEnabled = scrollView.isScrollEnabled
        self.canCancelContentTouches = scrollView.canCancelContentTouches
    }
}

private let savedScrollFlags = NSMapTable<UIScrollView, SavedScrollFlags>.weakToStrongObjects()
private var hatchActive = false

private func configureAncestorViewport(for view: UIView) {
    guard hatchActive else { return }
    var current = view.superview
    while let ancestor = current {
        if let scrollView = ancestor as? UIScrollView {
            if savedScrollFlags.object(forKey: scrollView) == nil {
                savedScrollFlags.setObject(SavedScrollFlags(scrollView), forKey: scrollView)
            }
            scrollView.delaysContentTouches = false
            scrollView.isScrollEnabled = false
            scrollView.canCancelContentTouches = false
        }
        current = ancestor.superview
    }
}
#endif

func worldTouchHatch(_ element: ExactElement) {
    #if os(iOS)
    guard let view = element.view else { return }
    hatchActive = true
    configureAncestorViewport(for: view)
    if element.isNew {
        DispatchQueue.main.async { [weak view] in
            guard let view, hatchActive else { return }
            configureAncestorViewport(for: view)
        }
    }
    #endif
}

func worldTouchHatchEnded(_ element: ExactElement) {
    #if os(iOS)
    hatchActive = false
    let enumerator = savedScrollFlags.keyEnumerator()
    while let scrollView = enumerator.nextObject() as? UIScrollView {
        if let flags = savedScrollFlags.object(forKey: scrollView) {
            scrollView.delaysContentTouches = flags.delaysContentTouches
            scrollView.isScrollEnabled = flags.isScrollEnabled
            scrollView.canCancelContentTouches = flags.canCancelContentTouches
        }
    }
    savedScrollFlags.removeAllObjects()
    #endif
}
