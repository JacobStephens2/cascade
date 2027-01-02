import SwiftUI

/// Optional account controls for syncing listening time across devices. Renders
/// nothing when no sync backend is configured. Shared by the macOS and iOS UIs.
/// The core holds the account; this renders its snapshot and sends its commands.
struct AccountControlsView: View {
    @Environment(AppStore.self) private var store
    @State private var email = ""
    @State private var link = ""

    var body: some View {
        if store.syncAvailable {
            let account = store.snapshot.account
            VStack(spacing: 8) {
                if let signedInLabel = account.signedInLabel {
                    Text(signedInLabel).lettering(13, CascadeColors.inkDim)
                    HStack(spacing: 16) {
                        Button("Sign out") { store.dispatch(.signOut) }
                        Button("Delete data") { store.dispatch(.deleteListeningData(newDeviceId: UUID().uuidString)) }
                            .disabled(account.busy)
                        Button("Delete account", role: .destructive) { store.dispatch(.deleteAccount(newDeviceId: UUID().uuidString)) }
                            .foregroundStyle(CascadeColors.danger)
                            .disabled(account.busy)
                    }
                    .buttonStyle(.plain)
                    .lettering(13, CascadeColors.inkDim)
                } else {
                    Text("Sync across devices").headingLettering()
                    HStack(spacing: 8) {
                        TextField("", text: $email, prompt: prompt("you@example.com"))
                            .accessibilityLabel("Email")
                        Button("Email me a link") { store.dispatch(.requestSignInLink(email: email)) }
                            .buttonStyle(.ghostChip(active: true))
                            .disabled(account.busy)
                    }
                    HStack(spacing: 8) {
                        TextField("", text: $link, prompt: prompt("paste the sign-in link"))
                            .accessibilityLabel("Sign-in link")
                        Button("Sign in") {
                            store.dispatch(.submitSignInLink(input: link))
                            link = ""
                        }
                        .buttonStyle(.ghostChip(active: true))
                        .disabled(account.busy)
                    }
                }

                if let status = account.statusLabel {
                    Text(status).lettering(12, CascadeColors.inkDim)
                }
            }
            .textFieldStyle(WellFieldStyle())
            .frame(maxWidth: 360)
        }
    }

    private func prompt(_ text: String) -> Text {
        Text(text).foregroundColor(CascadeColors.inkFaint)
    }
}
