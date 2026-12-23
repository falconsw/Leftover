import SwiftUI

/// The panel opened from the menu bar: a ring per provider along the top and,
/// below, the selected account. "More" extends the card in place.
struct MenuBarPanel: View {
    let refresh: (String) -> Task<Void, Never>?
    let onSettings: () -> Void
    @ObservedObject var preferences: Preferences
    @EnvironmentObject private var model: PanelModel
    var route: (String) -> SignInRoute? = { _ in nil }
    var authorize: (String) -> Void = { _ in }
    var signIn: (String) -> Void = { _ in }
    @State private var selectedID: String?
    @State private var expanded = false
    /// The provider clicked and waiting on its refresh; its arc spins meanwhile.
    @State private var awaitingID: String?

    private var providers: [ProviderSnapshot] {
        model.menuProviders
    }

    private var selected: ProviderSnapshot? {
        if let selectedID, let match = providers.first(where: { $0.id == selectedID }) { return match }
        return model.menuBarSelection(preferredID: preferences.menuBarProviderID)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text("Leftover").font(.headline)
                Spacer()
                if !providers.isEmpty {
                    Text(providers.contains { $0.meterText != nil } ? L10n.t("Usage") :
                         (preferences.menuBarShowsRemaining ? L10n.t("Quota left") : L10n.t("Quota used")))
                        .font(.caption).foregroundStyle(.secondary)
                }
            }
            if !model.hiddenDepleted.isEmpty {
                HStack {
                    Text(L10n.t("Accounts with no quota left are hidden.")).font(.caption)
                    Spacer()
                    Button(L10n.t("Show accounts")) { preferences.hideDepletedAccounts = false }
                        .controlSize(.small)
                }
            }
            if providers.isEmpty && model.hiddenDepleted.isEmpty {
                Label(L10n.t("Connect an assistant to get started"), systemImage: "plus.circle")
                    .foregroundStyle(.secondary).padding(.vertical, 10)
            } else if !providers.isEmpty {
                if providers.count > visibleRows * columnCount {
                    ScrollView {
                        providerGrid.padding(.trailing, 10)
                    }
                    .frame(height: gridHeight)
                    .scrollIndicators(.visible)
                } else {
                    providerGrid
                }
                if let snapshot = selected {
                    Divider()
                    ViewThatFits(in: .vertical) {
                        details(snapshot).fixedSize(horizontal: false, vertical: true)
                        ScrollView { details(snapshot).padding(.trailing, 10) }
                    }
                    .frame(maxHeight: max(160, (NSScreen.main?.visibleFrame.height ?? 800) - gridHeight - 228))
                }
            }

            Divider()
            HStack {
                PanelFooterButton(title: L10n.t("Settings"), systemImage: "gearshape", action: onSettings)
                Spacer()
                if let snapshot = selected, model.readingIssue(for: snapshot) == nil {
                    refreshButton(snapshot).controlSize(.small)
                    Spacer()
                }
                PanelFooterButton(title: L10n.t("Quit"), systemImage: "power") { NSApp.terminate(nil) }
            }
            .padding(.top, -4)
        }
        .padding(16)
        .frame(width: 398, alignment: .leading)
        .background {
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .fill(Palette.menuCardSurface.opacity(1 - preferences.panelTransparency))
        }
        .onChange(of: selected?.id) { expanded = false }
        .onDisappear { selectedID = nil; expanded = false }
    }

    private func details(_ snapshot: ProviderSnapshot) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            if model.readingIssue(for: snapshot) != nil { readingActions(snapshot) }
            if snapshot.hasReading {
                ProviderDetail(snapshot: snapshot, activity: model.activity(for: snapshot),
                               now: model.now, expanded: $expanded, remaining: preferences.menuBarShowsRemaining)
            }
        }
    }

    private func readingActions(_ snapshot: ProviderSnapshot) -> some View {
        let id = snapshot.id
        let busy = model.isRefreshing(snapshot) || awaitingID == id
        let issue = model.readingIssue(for: snapshot)
        return VStack(alignment: .leading, spacing: 7) {
            if let issue {
                Label {
                    if let retry = model.failures[id]?.retryAt {
                        TimelineView(.explicit([Date(), retry])) { context in
                            if context.date < retry {
                                let time = retry.formatted(.dateTime.locale(L10n.locale).hour().minute().second())
                                Text(L10n.t("Request limit reached. Try again at \(time)."))
                            } else {
                                Text(L10n.t("The wait is over. You can refresh now."))
                            }
                        }
                        .fixedSize(horizontal: false, vertical: true)
                    } else {
                        Text(issue.message).fixedSize(horizontal: false, vertical: true)
                    }
                } icon: {
                    Image(systemName: busy ? "arrow.clockwise" : "info.circle")
                }
                .font(.callout)
                if issue.action == .login, case .guidance(let text) = route(id), text != issue.message {
                    Text(text).font(.caption).foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                }
                if snapshot.hasReading && model.failures[id] != nil {
                    Text(L10n.t("Showing the last successful reading."))
                        .font(.caption).foregroundStyle(.secondary)
                }
            }
            HStack(spacing: 8) {
                if !snapshot.hasReading {
                    Text(snapshot.displayName).font(.headline).lineLimit(1)
                }
                Spacer(minLength: 0)
                if issue?.action == .authorize {
                    Button(L10n.t("Allow access…")) { authorize(id) }.buttonStyle(.borderedProminent)
                } else if issue?.action == .login {
                    if let title = route(id)?.actionTitle {
                        Button(title) { signIn(id) }.buttonStyle(.borderedProminent)
                    } else {
                        Button(L10n.t("Connection settings"), action: onSettings)
                    }
                }
                refreshButton(snapshot)
            }
            .controlSize(.small)
            .disabled(busy)
        }
    }

    private func refreshButton(_ snapshot: ProviderSnapshot) -> some View {
        let id = snapshot.id
        let busy = model.isRefreshing(snapshot) || awaitingID == id
        return Button {
            guard let task = refresh(id) else { return }
            awaitingID = id
            Task {
                await task.value
                if awaitingID == id { awaitingID = nil }
            }
        } label: {
            Label(busy ? L10n.t("Reading…") : L10n.t("Refresh"), systemImage: "arrow.clockwise")
        }
        .help(L10n.t("Refresh \(snapshot.displayName)"))
        .disabled(busy)
    }

    private let columnCount = 2
    private let visibleRows = 5
    private let rowSpacing: CGFloat = 4

    private var gridHeight: CGFloat {
        let rows = min(visibleRows, (providers.count + columnCount - 1) / columnCount)
        return CGFloat(rows) * ProviderChip.height + CGFloat(max(0, rows - 1)) * rowSpacing
    }

    private var providerGrid: some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 6),
                                 count: min(columnCount, providers.count)), spacing: rowSpacing) {
            ForEach(providers) { snapshot in
                let id = snapshot.id
                let refreshing = model.isRefreshing(snapshot) || awaitingID == id
                Button {
                    selectedID = id
                } label: {
                    ProviderChip(snapshot: snapshot, selected: selected?.id == id,
                                 remaining: preferences.menuBarShowsRemaining,
                                 warning: model.failures[id] != nil || model.needsRenewal.contains(id),
                                 working: model.activity(for: snapshot)?.state == .working,
                                 refreshing: refreshing)
                }
                .buttonStyle(.plain)
                .pointerStyle(.link)
                .help(snapshot.displayName)
                .accessibilityAddTraits(selected?.id == id ? .isSelected : [])
            }
        }
    }
}

private struct ProviderChip: View {
    static let height: CGFloat = 38
    @EnvironmentObject private var model: PanelModel
    let snapshot: ProviderSnapshot
    let selected: Bool
    let remaining: Bool
    let warning: Bool
    let working: Bool
    let refreshing: Bool

    private var used: Double { min(max(snapshot.usedFraction ?? 0, 0), 1) }
    private var fraction: Double { remaining ? 1 - used : used }
    private var color: Color {
        if model.colorTransitionStyle == .ramp {
            return UsageBand.rampColor(for: used, watchLimit: model.watchLimit)
        }
        return UsageBand.band(for: used, watchLimit: model.watchLimit,
                              criticalLimit: model.criticalLimit).color()
    }

    var body: some View {
        HStack(spacing: 6) {
            ZStack {
                Circle().stroke(.quaternary, lineWidth: 2.5)
                if snapshot.usedFraction != nil {
                    Circle().trim(from: 0, to: fraction)
                        .stroke(color, style: StrokeStyle(lineWidth: 2.5, lineCap: .round))
                        .rotationEffect(.degrees(-90))
                }
                ProviderGlyphView(glyph: snapshot.glyph, size: 12)
                if working || refreshing {
                    SpinnerArc(color: working ? color : .secondary).frame(width: 29, height: 29)
                }
            }
            .frame(width: 22, height: 22)
            .accessibilityHidden(true)
            Text(snapshot.id == UsageSource.jetBrains.rawValue && snapshot.displayName == UsageSource.jetBrains.title
                 ? "JetBrains AI" : snapshot.displayName)
                .font(.system(size: 12, weight: .medium))
                .lineLimit(1).truncationMode(.middle)
            Spacer(minLength: 0)
            if warning {
                Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.orange).font(.caption)
            }
            Text(snapshot.usedFraction == nil ? (snapshot.meterText ?? "—") : Percent.menuLabel(used: used, remaining: remaining))
                .font(.system(size: 12, weight: .semibold)).monospacedDigit().fixedSize()
        }
        .padding(.horizontal, 8)
        .frame(height: Self.height)
        .background(Color.primary.opacity(selected ? 0.09 : 0.035), in: RoundedRectangle(cornerRadius: 8))
        .overlay {
            RoundedRectangle(cornerRadius: 8)
                .strokeBorder(selected ? model.accentColor.color.opacity(0.7) : .clear)
        }
        .contentShape(Rectangle())
    }
}

/// A provider's card: title and limit windows; "More" adds running sessions,
/// reset credits, Codex tokens and the DeepSeek breakdown.
private struct ProviderDetail: View {
    let snapshot: ProviderSnapshot
    let activity: ActivitySummary?
    let now: Date
    @Binding var expanded: Bool
    let remaining: Bool
    @EnvironmentObject private var model: PanelModel

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ProviderDetailContent(snapshot: snapshot, activity: activity, now: now,
                                  resetTimeFormat: model.resetTimeFormat,
                                  showsExtendedDetail: expanded, menuShowsRemaining: remaining)
                .environment(\.usageWatchLimit, model.watchLimit)
                .environment(\.usageCriticalLimit, model.criticalLimit)
                .environment(\.colorTransitionStyle, model.colorTransitionStyle)
                .environment(\.providerDetailWidth, 330)
                .environment(\.tooltipSecondaryInk, Palette.menuTextSecondary)
                .fixedSize(horizontal: false, vertical: true)

            if hasMore {
                HStack {
                    Spacer()
                    Button {
                        expanded.toggle()
                    } label: {
                        Label(expanded ? L10n.t("Less") : L10n.t("More"),
                              systemImage: expanded ? "chevron.up" : "chevron.down")
                            .font(.caption)
                    }
                    .buttonStyle(.borderless)
                    .pointerStyle(.link)
                    Spacer()
                }
                .padding(.top, 2)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// Whether "More" would add anything.
    private var hasMore: Bool {
        activity != nil
            || snapshot.hasAvailableResetCredits
            || snapshot.tokenUsage != nil
            || (snapshot.usageDetail?.hasUsage ?? false)
    }
}

/// The Settings / Quit buttons in the footer, highlighted on hover.
private struct PanelFooterButton: View {
    let title: String
    let systemImage: String
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            HStack(spacing: 5) {
                Image(systemName: systemImage)
                    .font(.system(size: 11, weight: .medium))
                Text(title)
                    .font(.system(size: 11.5, weight: .medium))
            }
            .foregroundStyle(hovering ? Color.primary : Color.secondary)
            .padding(.horizontal, 9)
            .padding(.vertical, 5)
            .background {
                RoundedRectangle(cornerRadius: 7, style: .continuous)
                    .fill(Color.primary.opacity(hovering ? 0.10 : 0))
            }
            .contentShape(RoundedRectangle(cornerRadius: 7, style: .continuous))
        }
        .buttonStyle(.plain)
        .pointerStyle(.link)
        .onHover { hovering = $0 }
        .animation(.easeOut(duration: 0.12), value: hovering)
    }
}

/// The thin arc spinning inside a ring while its provider is busy or refreshing.
private struct SpinnerArc: View {
    let color: Color
    @State private var spin = false

    var body: some View {
        Circle()
            .trim(from: 0, to: 0.22)
            .stroke(color, style: StrokeStyle(lineWidth: 2.5, lineCap: .round))
            .rotationEffect(.degrees(spin ? 360 : 0))
            .onAppear {
                withAnimation(.linear(duration: 0.9).repeatForever(autoreverses: false)) { spin = true }
            }
    }
}

