import AppKit

// Run from the repository root with swift scripts/icon.swift.
let folder = "src-tauri/icons"
let iconset = folder + "/KiteDive.iconset"
try FileManager.default.createDirectory(atPath: iconset, withIntermediateDirectories: true)
let art = NSImage(contentsOfFile: folder + "/kiki.png")!
for size in [16,32,128,256,512] {
    for scale in [1,2] {
        let n = size * scale
        let rep = NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:n,pixelsHigh:n,bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!
        NSGraphicsContext.saveGraphicsState()
        let ctx = NSGraphicsContext(bitmapImageRep:rep)!
        NSGraphicsContext.current = ctx
        ctx.imageInterpolation = .high
        ctx.cgContext.scaleBy(x: CGFloat(n)/1024, y: CGFloat(n)/1024)
        let tile = NSRect(x:100,y:100,width:824,height:824)
        NSBezierPath(roundedRect: tile,xRadius:222,yRadius:222).addClip()
        art.draw(in:tile.insetBy(dx:-3,dy:-3))
        NSGraphicsContext.restoreGraphicsState()
        let data = rep.representation(using:.png,properties:[:])!
        let suffix = scale == 1 ? "" : "@2x"
        try data.write(to:URL(fileURLWithPath:"\(iconset)/icon_\(size)x\(size)\(suffix).png"))
        if n == 256 {try data.write(to:URL(fileURLWithPath:folder + "/icon.png"))}
    }
}
let tool = Process()
tool.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
tool.arguments = ["-c", "icns", iconset]
try tool.run()
tool.waitUntilExit()
exit(tool.terminationStatus)
