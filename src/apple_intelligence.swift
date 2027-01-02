import Foundation
#if canImport(FoundationModels) && !HEX_NO_APPLE_INTELLIGENCE
import FoundationModels
#endif

private struct BridgeError: LocalizedError {
    let message: String

    init(_ message: String) {
        self.message = message
    }

    var errorDescription: String? { message }
}

/// One cleaned dictation: plain text out, wrapped so Rust decodes it the way
/// it decodes every other bridge answer.
private struct BridgeText: Codable {
    let text: String
}

/// Distinguishes an oversized prompt so Rust can shorten the excerpt once.
private let contextWindowMarker = "context-window:"
/// A refused or guardrail-blocked transcript, which retrying won't change.
private let refusalMarker = "refused:"

#if canImport(FoundationModels) && !HEX_NO_APPLE_INTELLIGENCE
/// One plain-text pass: a cleaned or restyled transcript, with no guided
/// structure. Only a plain string gets the permissive guardrails. The answer
/// is the model's own words, so a caller judges it before using it.
/// `temperature` lets a caller ask for more variation than the cleanup's 0.2.
@available(macOS 26.0, *)
private func respondText(
    instructions: String,
    prompt: String,
    temperature: Double,
    maximumResponseTokens: Int
) async throws -> String {
    let model = SystemLanguageModel(
        useCase: .general,
        guardrails: .permissiveContentTransformations
    )
    let session = LanguageModelSession(model: model, instructions: instructions)
    do {
        return try await session.respond(
            to: prompt,
            options: GenerationOptions(temperature: temperature, maximumResponseTokens: maximumResponseTokens)
        ).content
    } catch LanguageModelSession.GenerationError.exceededContextWindowSize(let context) {
        throw BridgeError("\(contextWindowMarker) \(context.debugDescription)")
    } catch LanguageModelSession.GenerationError.refusal(_, let context) {
        throw BridgeError("\(refusalMarker) \(context.debugDescription)")
    } catch LanguageModelSession.GenerationError.guardrailViolation(let context) {
        throw BridgeError("\(refusalMarker) \(context.debugDescription)")
    }
}
#endif

private final class BlockingResult<Value: Sendable>: @unchecked Sendable {
    private let lock = NSLock()
    private var value: Result<Value, Error>?

    func store(_ value: Result<Value, Error>) {
        lock.withLock { self.value = value }
    }

    func take() -> Result<Value, Error> {
        lock.withLock { value! }
    }
}

/// Runs `operation` and waits at most `timeout` for it, at user-initiated
/// priority: a person waits on it to paste.
private func blocking<Value: Sendable>(
    timeout: TimeInterval,
    _ operation: @escaping @Sendable () async throws -> Value
) -> Result<Value, Error> {
    let semaphore = DispatchSemaphore(value: 0)
    let result = BlockingResult<Value>()
    let task = Task.detached(priority: .userInitiated) {
        do {
            result.store(.success(try await operation()))
        } catch {
            result.store(.failure(error))
        }
        semaphore.signal()
    }
    guard semaphore.wait(timeout: .now() + timeout) == .success else {
        task.cancel()
        return .failure(BridgeError("Apple Intelligence timed out."))
    }
    return result.take()
}

private func writeError(
    _ error: Error,
    to destination: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>?
) {
    destination?.pointee = strdup(
        (error as? LocalizedError)?.errorDescription ?? error.localizedDescription
    )
}

/// 0 available, 1 device not eligible, 2 Apple Intelligence off,
/// 3 model not ready, 4 unsupported macOS, 5 unknown reason.
@_cdecl("hex_apple_intelligence_availability")
public func hexAppleIntelligenceAvailability() -> Int32 {
    #if canImport(FoundationModels) && !HEX_NO_APPLE_INTELLIGENCE
    guard #available(macOS 26.0, *) else { return 4 }
    switch SystemLanguageModel.default.availability {
    case .available:
        return 0
    case .unavailable(.deviceNotEligible):
        return 1
    case .unavailable(.appleIntelligenceNotEnabled):
        return 2
    case .unavailable(.modelNotReady):
        return 3
    case .unavailable:
        return 5
    }
    #else
    return 4
    #endif
}

/// Runs one generation and returns its JSON, or nil with `errorOutput` set.
private func bridgeCall<Value: Encodable & Sendable>(
    _ instructions: UnsafePointer<CChar>?,
    _ prompt: UnsafePointer<CChar>?,
    _ timeoutMs: UInt64,
    _ errorOutput: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>?,
    _ operation: @escaping @Sendable (String, String) async throws -> Value
) -> UnsafeMutablePointer<CChar>? {
    guard let instructions, let prompt else {
        writeError(BridgeError("Apple Intelligence requires macOS 26."), to: errorOutput)
        return nil
    }
    let instructionText = String(cString: instructions)
    let promptText = String(cString: prompt)
    let result = blocking(timeout: TimeInterval(timeoutMs) / 1_000) {
        try await operation(instructionText, promptText)
    }
    switch result {
    case .success(let value):
        do {
            let data = try JSONEncoder().encode(value)
            return strdup(String(decoding: data, as: UTF8.self))
        } catch {
            writeError(error, to: errorOutput)
            return nil
        }
    case .failure(let failure):
        writeError(failure, to: errorOutput)
        return nil
    }
}

@_cdecl("hex_apple_intelligence_text")
public func hexAppleIntelligenceText(
    _ instructions: UnsafePointer<CChar>?,
    _ prompt: UnsafePointer<CChar>?,
    _ temperature: Double,
    _ timeoutMs: UInt64,
    _ errorOutput: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>?
) -> UnsafeMutablePointer<CChar>? {
    #if canImport(FoundationModels) && !HEX_NO_APPLE_INTELLIGENCE
    guard #available(macOS 26.0, *) else {
        writeError(BridgeError("Apple Intelligence requires macOS 26."), to: errorOutput)
        return nil
    }
    return bridgeCall(instructions, prompt, timeoutMs, errorOutput) { instructions, prompt in
        let text = try await respondText(
            instructions: instructions,
            prompt: prompt,
            temperature: temperature,
            maximumResponseTokens: 1024
        )
        return BridgeText(text: text)
    }
    #else
    writeError(BridgeError("Apple Intelligence requires macOS 26."), to: errorOutput)
    return nil
    #endif
}

/// How long a prewarmed session is kept. The system unloads the model about
/// six seconds after its last use, so Rust prewarms again every five seconds
/// while a dictation records; each session lives just long enough to overlap
/// the next and is then released.
private let prewarmHoldNanoseconds: UInt64 = 6_000_000_000

/// Asks the system to load the on-device model, and cache `instructions`, in
/// the background, so the pass after a dictation finds it ready. Returns at
/// once; does nothing before macOS 26 or without FoundationModels.
@_cdecl("hex_apple_intelligence_prewarm")
public func hexAppleIntelligencePrewarm(_ instructions: UnsafePointer<CChar>?) {
    #if canImport(FoundationModels) && !HEX_NO_APPLE_INTELLIGENCE
    guard #available(macOS 26.0, *), let instructions else { return }
    let instructionText = String(cString: instructions)
    Task.detached(priority: .userInitiated) {
        let session = LanguageModelSession(
            model: SystemLanguageModel(
                useCase: .general,
                guardrails: .permissiveContentTransformations
            ),
            instructions: instructionText
        )
        session.prewarm()
        try? await Task.sleep(nanoseconds: prewarmHoldNanoseconds)
        withExtendedLifetime(session) {}
    }
    #endif
}

@_cdecl("hex_apple_intelligence_free_string")
public func hexAppleIntelligenceFreeString(_ string: UnsafeMutablePointer<CChar>?) {
    free(string)
}
