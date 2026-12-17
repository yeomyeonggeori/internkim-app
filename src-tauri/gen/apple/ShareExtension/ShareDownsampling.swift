import ImageIO
import UIKit

enum ShareDownsampling {
    static func downsampled(_ url: URL, largestPixels: CGFloat) -> CGImage? {
        CGImageSourceCreateWithURL(url as CFURL, uncached).flatMap { thumbnail(of: $0, largestPixels: largestPixels) }
    }

    static func downsampled(_ data: Data, largestPixels: CGFloat) -> CGImage? {
        CGImageSourceCreateWithData(data as CFData, uncached).flatMap { thumbnail(of: $0, largestPixels: largestPixels) }
    }

    private static let uncached = [kCGImageSourceShouldCache: false] as CFDictionary

    private static func thumbnail(of source: CGImageSource, largestPixels: CGFloat) -> CGImage? {
        let options = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: largestPixels,
        ] as CFDictionary
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options)
    }
}
