import AppKit
import Combine
import SwiftUI

/// The menu bar item: at rest, a one-line summary of a provider; clicked, the panel.
@MainActor
final class MenuBarController {
    private let item: NSStatusItem
    private let popover = NSPopover()
    private let model: PanelModel
    private let onOpen: () -> Void
    private let preferences: Preferences
    private var cancellables: Set<AnyCancellable> = []

    init(model: PanelModel, refresh: @escaping (String) -> Task<Void, Never>?,
         store: UsageStore? = nil, onSettings: @escaping () -> Void, onOpen: @escaping () -> Void = {},
         preferences: Preferences) {
        self.model = model
        self.onOpen = onOpen
        self.preferences = preferences
        item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)

        popover.behavior = .transient
        popover.animates = true
        let panel = MenuBarPanel(refresh: refresh, onSettings: { [weak popover] in
            popover?.performClose(nil)
            onSettings()
        }, preferences: preferences, route: { [weak store] in store?.signInRoute(for: $0) },
        authorize: { [weak store] in store?.reauthorize(providerID: $0) },
        signIn: { [weak store, weak popover] id in
            popover?.performClose(nil)
            if store?.openAccountSource(providerID: id) != true { onSettings() }
        })
        store?.$readingFailures.assign(to: &model.$failures)
        store?.$needsRenewal.assign(to: &model.$needsRenewal)
        let hosting = NSHostingController(rootView: AnyView(panel.environmentObject(model)))
        hosting.sizingOptions = [.preferredContentSize]
        popover.contentViewController = hosting

        if let button = item.button {
            let logo = NSImage(named: "MenuBarIcon")
            logo?.size = NSSize(width: 18, height: 18)
            logo?.isTemplate = true
            logo?.accessibilityDescription = "Leftover"
            button.image = logo
            button.imagePosition = .imageLeading
            button.action = #selector(toggle)
            button.target = self
        }

        updateTitle()
        model.objectWillChange
            .merge(with: preferences.objectWillChange)
            .receive(on: RunLoop.main)
            .sink { [weak self] in self?.updateTitle() }
            .store(in: &cancellables)
    }

    /// The chosen provider's percentage, or the most used one's, in the style set in Settings.
    private func updateTitle() {
        guard let button = item.button else { return }
        button.font = .monospacedDigitSystemFont(ofSize: NSFont.systemFontSize, weight: .medium)
        guard let snapshot = model.menuBarSelection(preferredID: preferences.menuBarProviderID) else {
            button.title = ""
            button.toolTip = model.hiddenDepleted.isEmpty
                ? L10n.t("Connect an assistant to get started")
                : L10n.t("Accounts with no quota left are hidden.")
            return
        }
        let issue = model.readingIssue(for: snapshot)
        guard let used = snapshot.usedFraction else {
            let name = preferences.menuBarTitleStyle == .namePercent ? snapshot.displayName + " " : ""
            let indicator = snapshot.meterText ?? (model.isRefreshing(snapshot) ? "…" : "—")
            button.title = preferences.menuBarTitleStyle == .logoOnly ? "" : " " + name + indicator
            button.toolTip = snapshot.displayName + " · " + (issue?.message ?? snapshot.meterText ?? L10n.t("Open for details"))
            return
        }
        let percent = Percent.menuLabel(used: used, remaining: preferences.menuBarShowsRemaining)
        let text = preferences.menuBarTitleStyle == .namePercent
            ? snapshot.displayName + " " + percent : percent
        let metric = preferences.menuBarShowsRemaining ? L10n.t("Quota left") : L10n.t("Quota used")
        button.toolTip = "\(snapshot.displayName) · \(metric) · " + percent
        if let issue { button.toolTip = snapshot.displayName + " · " + issue.message }
        button.title = preferences.menuBarTitleStyle == .logoOnly ? "" : " " + text + (issue == nil ? "" : " !")
    }

    /// Hides the material AppKit puts behind a popover, so the panel's own
    /// surface shows and its opacity setting means something: with the
    /// material left in, a dark backdrop showed however transparent the panel was.
    private func hidePopoverMaterial() {
        guard let content = popover.contentViewController?.view.window?.contentView else { return }
        for sub in content.subviews {
            if let effect = sub as? NSVisualEffectView { effect.isHidden = true }
        }
        popover.contentViewController?.view.wantsLayer = true
        popover.contentViewController?.view.layer?.backgroundColor = NSColor.clear.cgColor
    }

    @objc private func toggle() {
        if popover.isShown {
            popover.performClose(nil)
        } else {
            show()
            onOpen()
        }
    }

    private func show() {
        guard let button = item.button else { return }
        // Left alone the popover takes the menu bar's look, which follows
        // the wallpaper rather than the theme chosen in Settings.
        popover.appearance = NSAppearance(
            named: NSApp.effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) ?? .aqua)
        popover.show(relativeTo: button.bounds, of: button, preferredEdge: .minY)
        popover.contentViewController?.view.window?.makeKey()
        hidePopoverMaterial()
    }
}
