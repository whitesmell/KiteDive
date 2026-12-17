#!/bin/bash
# Run production Vision matching and dispatch guards against in-memory fixtures.
# No desktop access, microphone, or input events.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -f "$work/test" "$work/check.m"; rmdir "$work"' EXIT
source_file=src-tauri/native/Music.inc
cat > "$work/check.m" <<'OBJC'
#import <AppKit/AppKit.h>
#import <Vision/Vision.h>
#include <assert.h>
static int count;
static uint64_t current=1;
static bool od_live(uint64_t epoch){return epoch==current;}
static NSDictionary *fail(NSString *error){return @{@"error":error};}
static BOOL playerValid(NSDictionary *t,uint64_t epoch){return od_live(epoch);}
static CGRect rect(NSDictionary *t){return CGRectMake(0,0,1200,760);}
static NSDictionary *musicOperation(NSDictionary *r){
    if(r[@"blocked"])return @{@"wait":@YES};
    count++;
    if(r[@"lost"])return fail(@"unknown");
    return @{};
}
static NSDictionary *captureRegion(NSDictionary *t,uint64_t epoch,BOOL local,BOOL clock){
    NSBitmapImageRep *img=[[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL pixelsWide:1200
      pixelsHigh:760 bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO
      colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
    [NSGraphicsContext saveGraphicsState];
    NSGraphicsContext.currentContext=[NSGraphicsContext graphicsContextWithBitmapImageRep:img];
    [NSColor.whiteColor setFill]; NSRectFill(rect(t));
    NSDictionary *style=@{NSFontAttributeName:[NSFont systemFontOfSize:24],
                          NSForegroundColorAttributeName:NSColor.blackColor};
    [@"歌名/歌手" drawAtPoint:NSMakePoint(305,650) withAttributes:style];
    [@"专辑" drawAtPoint:NSMakePoint(890,650) withAttributes:style];
    [@"时长" drawAtPoint:NSMakePoint(1100,650) withAttributes:style];
    BOOL dual=[t[@"dual"] boolValue];
    NSString *title=dual?@"勇气":@"光辉岁月";
    [title drawAtPoint:NSMakePoint(305,540) withAttributes:style];
    [(dual?@"梁静茹":@"OTHER") drawAtPoint:NSMakePoint(305,512) withAttributes:style];
    [title drawAtPoint:NSMakePoint(305,440) withAttributes:style];
    [(dual?@"棉子":@"BEYOND") drawAtPoint:NSMakePoint(305,412) withAttributes:style];
    if(dual){
        [@"歌手：梁静茹" drawAtPoint:NSMakePoint(305,700) withAttributes:style];
        [@"原唱" drawAtPoint:NSMakePoint(510,540) withAttributes:style];
        [@"原唱" drawAtPoint:NSMakePoint(510,440) withAttributes:style];
    }
    [NSGraphicsContext restoreGraphicsState];
    NSData *png=[img representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
    return @{@"image":[png base64EncodedStringWithOptions:0]};
}
OBJC
# Include only the functions under test. The real event posting code is never linked.
sed -n '/^static NSString \*songKey(/,/^}/p; /^static NSString \*musicArtistLabel(/,/^}/p; /^static NSDictionary \*musicLocate(/,/^}/p; /^static NSDictionary \*dispatchMusic(/,/^}/p' "$source_file" |
  sed '/double top=0/i\
    for(VNRecognizedTextObservation *o in request.results)NSLog(@"fixture %@ %.2f",[o topCandidates:1].firstObject.string,[o topCandidates:1].firstObject.confidence);
  ' >> "$work/check.m"
cat >> "$work/check.m" <<'OBJC'
int main(int argc,char **argv){@autoreleasepool{
    if(argc>1){
        puts([captureRegion(@{@"dual":@(strcmp(argv[1],"dual")==0)},2,YES,NO)[@"image"] UTF8String]);
        return 0;
    }
    NSDictionary *first=@{@"op":@"musicSelect",@"epoch":@1};
    NSDictionary *second=@{@"op":@"musicConfirmClick",@"epoch":@1};
    assert(dispatchMusic(second)[@"error"]);
    NSDictionary *blocked=@{@"op":@"musicSelect",@"epoch":@1,@"blocked":@YES};
    assert(dispatchMusic(blocked)[@"wait"] && count==0);
    assert(!dispatchMusic(first)[@"error"] && count==1);
    assert(dispatchMusic(first)[@"error"] && count==1);
    assert(!dispatchMusic(second)[@"error"] && count==2);
    assert(dispatchMusic(second)[@"error"] && count==2);
    current++;
    assert(dispatchMusic(first)[@"error"] && count==2);
    NSDictionary *lost=@{@"op":@"musicType",@"epoch":@2,@"lost":@YES};
    assert(dispatchMusic(lost)[@"error"] && count==3);
    assert(dispatchMusic(lost)[@"error"] && count==3);
    puts("PASS dispatch: ordering, obstruction, duplicate, stale epoch, lost receipt");
    for(NSString *artist in @[@"",@"BEYOND",@"MISSING"]){
        NSDictionary *result=musicLocate(@{@"target":@{},@"image":captureRegion(@{},2,YES,NO)[@"image"],@"title":@"光辉岁月",@"artist":artist});
        NSLog(@"Vision %@ %@",artist,result);
        if(!artist.length)assert([result[@"candidates"] count]==2);
        else if([artist isEqual:@"BEYOND"])assert([result[@"found"] boolValue] && fabs([result[@"y"] doubleValue]-305)<15);
        else assert([result[@"found"] isEqual:@NO]);
    }
    puts("PASS Vision: ambiguous, matching second row, absent artist");
    NSString *sample=captureRegion(@{@"dual":@YES},2,YES,NO)[@"image"];
    NSData *imageData=[[NSData alloc]initWithBase64EncodedString:sample options:0];
    NSBitmapImageRep *page=[[NSBitmapImageRep alloc]initWithData:imageData];
    NSString *label=musicArtistLabel(page,rect(@{}),305./1200.,211./760.);
    assert([label isEqual:@"梁静茹"]);
    puts("PASS cropped artist label");
}return 0;}
OBJC
clang -O2 -fobjc-arc -Wno-deprecated-declarations -framework AppKit -framework Vision "$work/check.m" -o "$work/test"
"$work/test"
if [[ -n "${1:-}" ]]; then
  python3 - "$work/test" "$1/Contents/MacOS/KiteDive" <<'PY'
import json, subprocess, sys
image = subprocess.check_output([sys.argv[1], "fixture"], text=True).strip()
dual = subprocess.check_output([sys.argv[1], "dual"], text=True).strip()
frame = dict(image=image, target=dict(bounds=dict(X=0,Y=0,Width=1200,Height=760)),
             title="光辉岁月", artist="BEYOND", op="ignored")
with subprocess.Popen([sys.argv[2], "--music-vision"], stdin=subprocess.PIPE,
                      stdout=subprocess.PIPE, text=True) as worker:
    try:
        cases = [dict(frame, artist=None)] + [frame]*12
        cases += [dict(frame, image=dual, title="勇气", artist=a) for a in (None,"梁静茹","棉子")]
        lines, _ = worker.communicate("".join(json.dumps(case)+"\n" for case in cases), timeout=90)
    except subprocess.TimeoutExpired:
        worker.kill()
        raise
    assert worker.returncode == 0 and len(lines.splitlines()) == len(cases)
    ambiguous = json.loads(lines.splitlines()[0])
    assert len(ambiguous.get("candidates",[]))==2 and "ocrError" not in ambiguous, ambiguous
    for line in lines.splitlines()[1:13]:
        result = json.loads(line)
        assert result.get("found") and abs(result["y"] - 305) < 15, result
    choices, first, second = map(json.loads, lines.splitlines()[-3:])
    assert [r["artist"] for r in choices["candidates"]] == ["梁静茹","棉子"], choices
    assert first.get("found") and second.get("found") and first["y"] < second["y"], (first,second)
print("PASS packaged Vision worker: 12 consecutive matches and dual-original 勇气")
PY
fi
