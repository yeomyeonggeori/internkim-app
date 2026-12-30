import AVFoundation
import Speech
import Tauri
import UIKit
import WebKit

class ListenRequest: Decodable {
    let language: String
    let onLevel: Channel
    let onWords: Channel
}

class SpeechRecognitionPlugin: Plugin {
    private var listening: Listening?

    @objc public func listen(_ invoke: Invoke) throws {
        let request = try invoke.parseArgs(ListenRequest.self)
        SFSpeechRecognizer.requestAuthorization { status in
            guard status == .authorized else {
                invoke.reject("the app may not recognize speech on this phone")
                return
            }
            AVAudioSession.sharedInstance().requestRecordPermission { isGranted in
                guard isGranted else {
                    invoke.reject("the app may not use the microphone on this phone")
                    return
                }
                DispatchQueue.main.async { self.start(invoke, request) }
            }
        }
    }

    @objc public func finish(_ invoke: Invoke) {
        DispatchQueue.main.async {
            self.listening?.finish()
            invoke.resolve()
        }
    }

    @objc public func cancel(_ invoke: Invoke) {
        DispatchQueue.main.async {
            self.listening?.cancel()
            invoke.resolve()
        }
    }

    private func start(_ invoke: Invoke, _ request: ListenRequest) {
        listening?.cancel()
        guard let recognizer = SFSpeechRecognizer(locale: Locale(identifier: request.language)), recognizer.isAvailable else {
            invoke.reject("this phone cannot recognize speech in \(request.language) now")
            return
        }
        let started = Listening(invoke: invoke, onLevel: request.onLevel, onWords: request.onWords) { self.listening = nil }
        listening = started
        started.start(with: recognizer)
    }
}

@_cdecl("init_plugin_speech_recognition")
public func initPlugin() -> Plugin {
    return SpeechRecognitionPlugin()
}
