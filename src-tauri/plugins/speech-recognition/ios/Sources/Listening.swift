import AVFoundation
import Speech
import Tauri

struct HeardLevel: Encodable {
    let level: Float
}

struct Heard: Encodable {
    let text: String
}

struct ListeningError: LocalizedError {
    let errorDescription: String?
}

final class Listening {
    private let invoke: Invoke
    private let onLevel: Channel
    private let onWords: Channel
    private let onEnd: () -> Void
    private let engine = AVAudioEngine()
    private let audio = SFSpeechAudioBufferRecognitionRequest()
    private var task: SFSpeechRecognitionTask?
    private var transcript = Transcript()
    private var hasEnded = false

    init(invoke: Invoke, onLevel: Channel, onWords: Channel, onEnd: @escaping () -> Void) {
        self.invoke = invoke
        self.onLevel = onLevel
        self.onWords = onWords
        self.onEnd = onEnd
    }

    func start(with recognizer: SFSpeechRecognizer) {
        do {
            try startMicrophone()
        } catch {
            end { $0.reject("the microphone did not start: \(error.localizedDescription)") }
            return
        }
        audio.shouldReportPartialResults = true
        audio.requiresOnDeviceRecognition = recognizer.supportsOnDeviceRecognition
        if #available(iOS 16, *) { audio.addsPunctuation = true }
        task = recognizer.recognitionTask(with: audio) { result, error in
            DispatchQueue.main.async { self.take(result, error) }
        }
        report(level: 0)
    }

    func finish() {
        stopMicrophone()
        audio.endAudio()
    }

    func cancel() {
        end { $0.resolve(Heard(text: "")) }
    }

    private func take(_ result: SFSpeechRecognitionResult?, _ error: Error?) {
        if let result = result {
            transcript.hear(result.bestTranscription.formattedString, endsUtterance: result.speechRecognitionMetadata != nil)
            reportWords()
            if result.isFinal { return endWithWhatWasHeard() }
        }
        guard let error = error else { return }
        if !transcript.text.isEmpty { return endWithWhatWasHeard() }
        end { $0.reject("nothing was recognized: \(error.localizedDescription)") }
    }

    private func endWithWhatWasHeard() {
        let text = transcript.text
        end { $0.resolve(Heard(text: text)) }
    }

    private func end(_ answer: (Invoke) -> Void) {
        guard !hasEnded else { return }
        hasEnded = true
        stopMicrophone()
        task?.cancel()
        letOtherSoundsResume()
        onEnd()
        answer(invoke)
    }

    private func startMicrophone() throws {
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.record, mode: .measurement, options: .duckOthers)
        try session.setActive(true, options: .notifyOthersOnDeactivation)
        let format = engine.inputNode.outputFormat(forBus: 0)
        guard format.sampleRate > 0, format.channelCount > 0 else {
            throw ListeningError(errorDescription: "this device has no microphone to listen with")
        }
        engine.inputNode.installTap(onBus: 0, bufferSize: 2048, format: format) { [audio, weak self] buffer, _ in
            audio.append(buffer)
            self?.report(level: loudness(of: buffer))
        }
        engine.prepare()
        try engine.start()
    }

    private func stopMicrophone() {
        guard engine.isRunning else { return }
        engine.stop()
        engine.inputNode.removeTap(onBus: 0)
    }

    private func letOtherSoundsResume() {
        do {
            try AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        } catch {
            Logger.error("the audio session did not end: \(error.localizedDescription)")
        }
    }

    private func reportWords() {
        do {
            try onWords.send(Heard(text: transcript.text))
        } catch {
            Logger.error("what was heard so far was not reported: \(error)")
        }
    }

    private func report(level: Float) {
        do {
            try onLevel.send(HeardLevel(level: level))
        } catch {
            Logger.error("how loud the microphone is was not reported: \(error)")
        }
    }
}

private let speechLoudnessGain: Float = 4

private func loudness(of buffer: AVAudioPCMBuffer) -> Float {
    guard let samples = buffer.floatChannelData?[0], buffer.frameLength > 0 else { return 0 }
    let count = Int(buffer.frameLength)
    let sumOfSquares = (0..<count).reduce(Float(0)) { $0 + samples[$1] * samples[$1] }
    return min(1, (sumOfSquares / Float(count)).squareRoot() * speechLoudnessGain)
}
