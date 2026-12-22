import Foundation
import KindeSDK

/// Actions that require authentication and should be deferred until login completes.
enum PendingAuthAction {
    case showSettings
    case showChoir
    case openFile
    case pasteLink
    case loadExternal(Data, String) // (fileData, fileName)
}

/// Centralized authentication manager wrapping the Kinde SDK.
///
/// Provides observable auth state for SwiftUI and a "pending action" pattern:
/// when a gated action is attempted while logged out, the action is stored,
/// login is triggered, and on success the action is executed by the UI.
class AuthManager: ObservableObject {
    @Published var isAuthenticated: Bool = false
    @Published var pendingAction: PendingAuthAction?

    init() {
        isAuthenticated = KindeSDKAPI.auth.isAuthenticated()
    }

    // MARK: - Login

    /// Trigger the Kinde login flow.
    /// Optionally store an action to execute after successful authentication.
    func login(then action: PendingAuthAction? = nil) {
        pendingAction = action
        KindeSDKAPI.auth.login { [weak self] result in
            DispatchQueue.main.async {
                switch result {
                case .success:
                    self?.isAuthenticated = true
                    // pendingAction is consumed by the UI via onChange
                case .failure(let error):
                    self?.pendingAction = nil
                    if !KindeSDKAPI.auth.isUserCancellationErrorCode(error) {
                        print("[Auth] Login failed: \(error.localizedDescription)")
                    }
                }
            }
        }
    }

    // MARK: - Register

    /// Trigger the Kinde registration flow.
    func register(then action: PendingAuthAction? = nil) {
        pendingAction = action
        KindeSDKAPI.auth.register { [weak self] result in
            DispatchQueue.main.async {
                switch result {
                case .success:
                    self?.isAuthenticated = true
                case .failure(let error):
                    self?.pendingAction = nil
                    if !KindeSDKAPI.auth.isUserCancellationErrorCode(error) {
                        print("[Auth] Registration failed: \(error.localizedDescription)")
                    }
                }
            }
        }
    }

    // MARK: - Logout

    @Published var logoutFailed: Bool = false

    /// Get the current Kinde access token for API calls (e.g. WebSocket Authorization header).
    /// Call only when `isAuthenticated` is true; throws if not authenticated or token refresh fails.
    func getAccessToken() async throws -> String {
        try await KindeSDKAPI.auth.getToken(desiredToken: .accessToken)
    }

    /// Log the user out of Kinde.
    func logout() {
        KindeSDKAPI.auth.logout { [weak self] success in
            DispatchQueue.main.async {
                if success {
                    self?.isAuthenticated = false
                    self?.pendingAction = nil
                    self?.logoutFailed = false
                } else {
                    // Surface the failure so the UI can inform the user.
                    print("[Auth] Logout failed — session may still be active")
                    self?.logoutFailed = true
                }
            }
        }
    }

    // MARK: - Delete Account

    enum DeleteAccountError: LocalizedError {
        case missingServerUrl
        case invalidServerUrl
        case serverError(Int, String?)

        var errorDescription: String? {
            switch self {
            case .missingServerUrl:
                return "Server URL is not configured."
            case .invalidServerUrl:
                return "Invalid server URL."
            case .serverError(let code, let body):
                if let body = body, !body.isEmpty {
                    return "Failed to delete account (HTTP \(code)): \(body)"
                }
                return "Failed to delete account (HTTP \(code))."
            }
        }
    }

    /// Permanently delete the signed-in user's account via `DELETE /account`,
    /// then clear local credentials and sign out.
    func deleteAccount() async throws {
        let rawBase = (Bundle.main.object(forInfoDictionaryKey: "CHOIR_WS_BASE_URL") as? String)?
            .trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        guard !rawBase.isEmpty else { throw DeleteAccountError.missingServerUrl }
        let baseUrl = rawBase.hasSuffix("/") ? String(rawBase.dropLast()) : rawBase
        guard let url = URL(string: "\(baseUrl)/account") else {
            throw DeleteAccountError.invalidServerUrl
        }

        let token = try await getAccessToken()

        var request = URLRequest(url: url)
        request.httpMethod = "DELETE"
        request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")

        let (data, response) = try await URLSession.shared.data(for: request)
        guard let http = response as? HTTPURLResponse else {
            throw DeleteAccountError.serverError(0, nil)
        }
        guard (200..<300).contains(http.statusCode) else {
            let body = String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines)
            throw DeleteAccountError.serverError(http.statusCode, body)
        }

        // Clear local user-specific data and sign out.
        UserDefaults.standard.removeObject(forKey: "lastChoirName")
        UserDefaults.standard.removeObject(forKey: "lastChoirPassword")
        await MainActor.run {
            self.isAuthenticated = false
            self.pendingAction = nil
            self.logout()
        }
    }
}
