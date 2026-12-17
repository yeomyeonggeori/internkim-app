import UniformTypeIdentifiers
import XCTest

final class ShareMessageInputTests: XCTestCase {
    func testAPersonIsAddressedByTheirPersonID() throws {
        let colleague = ShareRecipient(kind: .person, name: "이샘플", conversationID: "conversation-1", personID: "person-1", lastMessageAt: nil)
        let input = try XCTUnwrap(ShareMessageInput.addressed(to: colleague, message: "  보고서  ", attachments: ["a/b.png"]))
        XCTAssertEqual(try encoded(input), ["targetType": "directMessage", "personHint": "person-1", "message": "보고서", "attachments": ["a/b.png"]])
    }

    func testTheAgentIsADirectMessageWithoutAPerson() throws {
        let input = try XCTUnwrap(ShareMessageInput.addressed(to: .agent(conversationID: nil, lastMessageAt: nil), message: "", attachments: ["a.pdf"]))
        XCTAssertEqual(try encoded(input), ["targetType": "directMessage", "message": "", "attachments": ["a.pdf"]])
    }

    func testAChannelIsSentAsTheRequester() throws {
        let channel = ShareRecipient(kind: .channel, name: "share-test", conversationID: "channel-1", personID: nil, lastMessageAt: nil)
        let input = try XCTUnwrap(ShareMessageInput.addressed(to: channel, message: "hi", attachments: []))
        XCTAssertEqual(try encoded(input), ["targetType": "channel", "channelID": "channel-1", "sender": "requester", "message": "hi", "attachments": []])
    }

    private func encoded(_ input: ShareMessageInput) throws -> NSDictionary {
        try XCTUnwrap(JSONSerialization.jsonObject(with: JSONEncoder().encode(input)) as? NSDictionary)
    }
}

final class ShareAnswerReadingTests: XCTestCase {
    func testOnlyASucceededOutcomeIsSent() {
        XCTAssertEqual(ShareAnswerReading.sendOutcome(status: 200, body: Data(#"{"outcome":"succeeded"}"#.utf8)), .sent)
        XCTAssertEqual(
            ShareAnswerReading.sendOutcome(status: 200, body: Data(#"{"outcome":"failed","message":"no such person","errorCode":"not_found"}"#.utf8)),
            .notSent(.refused(detail: "no such person"))
        )
        XCTAssertEqual(
            ShareAnswerReading.sendOutcome(status: 403, body: Data(#"{"outcome":"denied","errorCode":"approval_required"}"#.utf8)),
            .notSent(.refused(detail: "approval_required"))
        )
    }

    func testARefusalNamesItsCause() {
        XCTAssertEqual(ShareAnswerReading.sendOutcome(status: 401, body: Data(#"{"error":"token revoked","errorCode":"unauthorized"}"#.utf8)), .notSent(.signedOut))
        XCTAssertEqual(ShareAnswerReading.uploadFailure(status: 413, body: Data()), .tooLarge)
    }

    func testAnAnswerThatCannotBeReadMayHaveBeenSent() {
        XCTAssertEqual(ShareAnswerReading.sendOutcome(status: 504, body: Data("<html>gateway</html>".utf8)), .mayHaveBeenSent)
        XCTAssertEqual(ShareAnswerReading.sendOutcome(status: 504, body: Data(#"{"error":"timed out"}"#.utf8)), .mayHaveBeenSent)
        XCTAssertEqual(ShareAnswerReading.sendOutcome(status: 200, body: Data()), .mayHaveBeenSent)
        XCTAssertEqual(ShareAnswerReading.sendOutcome(status: 404, body: Data()), .notSent(.refused(detail: "")))
    }

    func testATimeoutMayHaveBeenSentButNoConnectionWasNot() {
        XCTAssertEqual(ShareAnswerReading.sendOutcome(transportFailure: URLError(.timedOut)), .mayHaveBeenSent)
        XCTAssertEqual(ShareAnswerReading.sendOutcome(transportFailure: URLError(.networkConnectionLost)), .mayHaveBeenSent)
        XCTAssertEqual(ShareAnswerReading.sendOutcome(transportFailure: URLError(.cannotConnectToHost)), .notSent(.unreachable))
    }

    func testTheUploadedPathIsRead() {
        XCTAssertEqual(ShareAnswerReading.uploadedPath(status: 200, body: Data(#"{"file":{"path":"uploads/a.png","sizeBytes":3}}"#.utf8)), "uploads/a.png")
        XCTAssertNil(ShareAnswerReading.uploadedPath(status: 500, body: Data(#"{"file":{"path":"uploads/a.png"}}"#.utf8)))
    }
}

final class ShareDestinationListTests: XCTestCase {
    private let listed = [
        ShareListedConversation(conversationID: "c-old", kind: .person, name: "박예시", personID: "p-2", lastMessageAt: "2026-12-16T08:00:00Z"),
        ShareListedConversation(conversationID: "c-none", kind: .channel, name: "마케팅팀", personID: nil, lastMessageAt: nil),
        ShareListedConversation(conversationID: "c-agent", kind: .agent, name: "fb4600b0", personID: nil, lastMessageAt: "2026-12-16T09:00:00Z"),
        ShareListedConversation(conversationID: "c-new", kind: .person, name: "이샘플", personID: "p-1", lastMessageAt: "2026-12-16T08:30:00.123Z"),
        ShareListedConversation(conversationID: "c-lost", kind: .person, name: "최견본", personID: nil, lastMessageAt: nil),
    ]

    func testTheAgentIsPinnedAndTheRestAreNewestFirst() {
        let list = ShareDestinationList(listed: listed)
        XCTAssertEqual(list.agent.conversationID, "c-agent")
        XCTAssertEqual(list.recent.map(\.conversationID), ["c-new", "c-old", "c-none"])
    }

    func testTheAgentIsShownWhenTheServerLeavesItOut() {
        let list = ShareDestinationList(listed: listed.filter { $0.kind != .agent })
        XCTAssertEqual(list.agent.kind, .agent)
        XCTAssertNil(list.agent.conversationID)
        XCTAssertTrue(list.matching("").showsAgent)
    }

    func testSearchFiltersPeopleAndChannelsByName() {
        let list = ShareDestinationList(listed: listed)
        XCTAssertEqual(list.matching("샘플").recent.map(\.name), ["이샘플"])
        XCTAssertFalse(list.matching("샘플").showsAgent)
        XCTAssertEqual(list.matching("마케팅").recent.map(\.name), ["마케팅팀"])
        XCTAssertTrue(list.matching("없는 이름").isEmpty)
    }

    func testASuggestedConversationIsFoundByItsID() {
        let list = ShareDestinationList(listed: listed)
        XCTAssertEqual(list.recipient(conversationID: "c-old")?.name, "박예시")
        XCTAssertNil(list.recipient(conversationID: "message:c-old"))
    }
}

final class ShareConversationCacheTests: XCTestCase {
    private var root: URL!

    override func setUpWithError() throws {
        root = FileManager.default.temporaryDirectory.appendingPathComponent("share-cache-\(UUID().uuidString)", isDirectory: true)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: root)
    }

    func testAnotherAccountNeverSeesTheCache() {
        let first = ShareConversationCache(root: root, origin: "https://example.com", token: "token-a")
        first.keep([ShareListedConversation(conversationID: "c", kind: .channel, name: "share-test", personID: nil, lastMessageAt: nil)])
        first.keepPicture(Data([1, 2, 3]), personID: "p-1")

        let otherToken = ShareConversationCache(root: root, origin: "https://example.com", token: "token-b")
        let otherCompany = ShareConversationCache(root: root, origin: "https://other.example.com", token: "token-a")
        XCTAssertNil(otherToken.conversations())
        XCTAssertNil(otherToken.picture(personID: "p-1"))
        XCTAssertNil(otherCompany.conversations())
        XCTAssertEqual(first.conversations()?.map(\.name), ["share-test"])
    }

    func testOpeningAsAnotherAccountRemovesTheFormerOne() {
        let first = ShareConversationCache(root: root, origin: "https://example.com", token: "token-a")
        first.keep([])
        let second = ShareConversationCache(root: root, origin: "https://example.com", token: "token-b")
        second.forgetOtherAccounts()
        XCTAssertNil(first.conversations())
    }

    func testSigningOutRemovesEveryAccount() {
        let first = ShareConversationCache(root: root, origin: "https://example.com", token: "token-a")
        first.keep([])
        ShareConversationCache.forgetEveryAccount(in: root)
        XCTAssertNil(first.conversations())
    }
}

final class ShareSheetDetentTests: XCTestCase {
    func testALongListOpensWithFiveRowsShowing() {
        let heights = ShareSheetHeights.measure(available: 768, chrome: 140, list: 900, row: 60, sectionTitle: 26)
        XCTAssertEqual(heights.resting, 492)
        XCTAssertEqual(heights.expanded, 760)
    }

    func testAShortListOpensLowerButKeepsThreeRows() {
        let short = ShareSheetHeights.measure(available: 768, chrome: 140, list: 220, row: 60, sectionTitle: 26)
        XCTAssertEqual(short.resting, 360)
        let tiny = ShareSheetHeights.measure(available: 768, chrome: 140, list: 40, row: 60, sectionTitle: 26)
        XCTAssertEqual(tiny.resting, 320)
    }

    func testTheRestingSheetNeverOutgrowsTheExpandedOne() {
        let heights = ShareSheetHeights.measure(available: 768, chrome: 300, list: 900, row: 186, sectionTitle: 60)
        XCTAssertEqual(heights.resting, heights.expanded)
    }

    func testDraggingUpExpandsAndDownReturnsToRest() {
        XCTAssertEqual(ShareSheetDrag.outcome(from: .resting, moved: -60, predicted: -200), .move(.expanded))
        XCTAssertEqual(ShareSheetDrag.outcome(from: .expanded, moved: 60, predicted: 200), .move(.resting))
        XCTAssertEqual(ShareSheetDrag.outcome(from: .expanded, moved: 30, predicted: 40), .stay)
    }

    func testOnlyAClearDownwardDragFromRestCancels() {
        XCTAssertEqual(ShareSheetDrag.outcome(from: .resting, moved: 40, predicted: 60), .stay)
        XCTAssertEqual(ShareSheetDrag.outcome(from: .resting, moved: 150, predicted: 160), .dismiss)
        XCTAssertEqual(ShareSheetDrag.outcome(from: .resting, moved: 50, predicted: 300), .dismiss)
    }
}

final class ShareDeliveryRoundTests: XCTestCase {
    func testEveryoneSentConcludesAllSent() {
        var round = ShareDeliveryRound(checked: ["a", "b", "c"], alreadySent: [])
        while let next = round.next {
            round.record(.sent, for: next)
        }
        XCTAssertEqual(round.sent, ["a", "b", "c"])
        XCTAssertEqual(round.conclusion, .allSent)
    }

    func testAPartialFailureKeepsOnlyTheUnsent() {
        var round = ShareDeliveryRound(checked: ["a", "b", "c"], alreadySent: [])
        round.record(.sent, for: "a")
        round.record(.notSent(.refused(detail: "closed")), for: "b")
        XCTAssertEqual(round.next, "c")
        round.record(.sent, for: "c")
        XCTAssertEqual(round.unsent, ["b"])
        XCTAssertEqual(round.conclusion, .failed(.refused(detail: "closed"), sentCount: 2))
    }

    func testUnreachableStopsTheRest() {
        var round = ShareDeliveryRound(checked: ["a", "b", "c"], alreadySent: [])
        round.record(.sent, for: "a")
        round.record(.notSent(.unreachable), for: "b")
        XCTAssertNil(round.next)
        XCTAssertEqual(round.unsent, ["b", "c"])
        XCTAssertEqual(round.conclusion, .failed(.unreachable, sentCount: 1))
    }

    func testSignedOutStopsTheRest() {
        var round = ShareDeliveryRound(checked: ["a", "b"], alreadySent: [])
        round.record(.notSent(.signedOut), for: "a")
        XCTAssertNil(round.next)
        XCTAssertEqual(round.conclusion, .failed(.signedOut, sentCount: 0))
    }

    func testAMayHaveBeenSentRecipientIsKeptAndFlagged() {
        var round = ShareDeliveryRound(checked: ["a", "b", "c"], alreadySent: [])
        round.record(.mayHaveBeenSent, for: "a")
        round.record(.notSent(.tooLarge), for: "b")
        round.record(.sent, for: "c")
        XCTAssertEqual(round.unsent, ["a", "b"])
        XCTAssertEqual(round.conclusion, .mayHaveBeenSent(sentCount: 1))
    }

    func testARetryNeverIncludesASentRecipient() {
        var first = ShareDeliveryRound(checked: ["a", "b"], alreadySent: [])
        first.record(.sent, for: "a")
        first.record(.notSent(.refused(detail: "")), for: "b")
        let retry = ShareDeliveryRound(checked: ["a", "b"], alreadySent: Set(first.sent))
        XCTAssertEqual(retry.order, ["b"])
        XCTAssertEqual(retry.next, "b")
    }
}

final class ShareItemKindTests: XCTestCase {
    func testATextFileIsSentLikeAnyOtherFile() throws {
        for fileExtension in ["txt", "csv", "json", "html", "xml", "rtf", "ics", "vcf", "pdf", "zip", "m4a", "mp4", "heic"] {
            let type = try XCTUnwrap(UTType(filenameExtension: fileExtension))
            XCTAssertEqual(ShareItemKind.of(registered: [type.identifier], isNamed: true), .file(type), fileExtension)
            XCTAssertEqual(ShareItemKind.of(registered: ["public.file-url", type.identifier], isNamed: false), .file(type), fileExtension)
        }
    }

    func testTextAndLinksBesideAPictureAreNotFiles() {
        XCTAssertEqual(ShareItemKind.of(registered: ["public.utf8-plain-text"], isNamed: false), .accompanyingText)
        XCTAssertEqual(ShareItemKind.of(registered: ["public.url"], isNamed: false), .accompanyingText)
        XCTAssertEqual(ShareItemKind.of(registered: ["public.url"], isNamed: true), .accompanyingText)
        XCTAssertEqual(ShareItemKind.of(registered: ["public.url", "public.utf8-plain-text"], isNamed: true), .accompanyingText)
    }

    func testWhatCannotBeSentIsReportedRatherThanLeftOut() {
        XCTAssertEqual(ShareItemKind.of(registered: ["public.folder"], isNamed: true), .unsupported)
        XCTAssertEqual(ShareItemKind.of(registered: [], isNamed: false), .unsupported)
    }
}
