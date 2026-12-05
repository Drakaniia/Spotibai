// Unverified in v1 (no macOS/Xcode build environment; see docs/SPEC.md §6 & §9).
// iOS Keychain + WKWebsiteDataStore cookie helpers for Spotibai.

import Foundation
import Security
import Tauri
import WebKit

private struct KeyArgs: Decodable {
  let key: String
}

private struct SetArgs: Decodable {
  let key: String
  let value: String
}

private struct UrlArgs: Decodable {
  let url: String
}

class SecureStorePlugin: Plugin {
  private let service = "com.spotibai.app.securestore"

  private func baseQuery(_ key: String) -> [String: Any] {
    [
      kSecClass as String: kSecClassGenericPassword,
      kSecAttrService as String: service,
      kSecAttrAccount as String: key,
    ]
  }

  @objc public func get(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(KeyArgs.self)
    var query = baseQuery(args.key)
    query[kSecReturnData as String] = true
    query[kSecMatchLimit as String] = kSecMatchLimitOne

    var item: CFTypeRef?
    let status = SecItemCopyMatching(query as CFDictionary, &item)
    if status == errSecItemNotFound {
      invoke.resolve(["value": NSNull()])
      return
    }
    guard status == errSecSuccess, let data = item as? Data,
      let str = String(data: data, encoding: .utf8)
    else {
      invoke.reject("Keychain read failed (\(status))")
      return
    }
    invoke.resolve(["value": str])
  }

  @objc public func set(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetArgs.self)
    guard let data = args.value.data(using: .utf8) else {
      invoke.reject("invalid UTF-8 value")
      return
    }
    let query = baseQuery(args.key)
    SecItemDelete(query as CFDictionary)

    var attrs = query
    attrs[kSecValueData as String] = data
    attrs[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
    let status = SecItemAdd(attrs as CFDictionary, nil)
    if status != errSecSuccess {
      invoke.reject("Keychain write failed (\(status))")
      return
    }
    invoke.resolve([:])
  }

  @objc public func delete(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(KeyArgs.self)
    let status = SecItemDelete(baseQuery(args.key) as CFDictionary)
    if status != errSecSuccess && status != errSecItemNotFound {
      invoke.reject("Keychain delete failed (\(status))")
      return
    }
    invoke.resolve([:])
  }

  @objc public func clearWebviewCookies(_ invoke: Invoke) {
    DispatchQueue.main.async {
      let store = WKWebsiteDataStore.default()
      store.removeData(
        ofTypes: [WKWebsiteDataTypeCookies],
        modifiedSince: Date(timeIntervalSince1970: 0)
      ) {
        invoke.resolve([:])
      }
    }
  }

  @objc public func getWebviewCookie(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(UrlArgs.self)
    guard let target = URL(string: args.url), let host = target.host?.lowercased() else {
      invoke.reject("invalid url")
      return
    }
    DispatchQueue.main.async {
      WKWebsiteDataStore.default().httpCookieStore.getAllCookies { cookies in
        let header = cookies
          .filter { cookie in
            let domain = cookie.domain.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "."))
            return host == domain || host.hasSuffix("." + domain)
          }
          .map { "\($0.name)=\($0.value)" }
          .joined(separator: "; ")
        if header.isEmpty {
          invoke.resolve(["value": NSNull()])
        } else {
          invoke.resolve(["value": header])
        }
      }
    }
  }
}

@_cdecl("init_plugin_spotibai_secure_store")
public func initPlugin() -> Plugin {
  return SecureStorePlugin()
}
