struct Transcript {
    private(set) var text = ""
    private var endedUtterances = ""

    // On iOS 18 an on-device recognizer starts its transcription over after a
    // pause, so an utterance that ended is kept unless the next one repeats it.
    mutating func hear(_ latest: String, endsUtterance: Bool) {
        let isWhole = endedUtterances.isEmpty || latest.hasPrefix(endedUtterances)
        text = isWhole ? latest : "\(endedUtterances) \(latest)"
        if endsUtterance { endedUtterances = text }
    }
}
