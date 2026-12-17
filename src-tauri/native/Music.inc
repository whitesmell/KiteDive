// QQ Music exposes player metadata through Accessibility, but its web results
// are not AX rows in 11.11. Use local Vision for the visible results area only.
#import <Vision/Vision.h>
static const int64_t odInputTag=0x4f44697665;
static NSString * const musicBundle=@"com.tencent.QQMusicMac";
static NSString *songKey(NSString *s){
    return [[[s precomposedStringWithCompatibilityMapping] lowercaseString] stringByReplacingOccurrencesOfString:@" " withString:@""];
}
static void musicControls(AXUIElementRef node,NSMutableDictionary *found,int depth,int *remaining){
    if(!node||depth>7||--*remaining<0)return;
    NSString *role=attr(node,kAXRoleAttribute);
    if([role isEqual:@"AXButton"])found[@"buttons"]=@([found[@"buttons"] intValue]+1);
    if([role isEqual:@"AXRow"]||[role isEqual:@"AXWebArea"]||[role isEqual:@"AXMenuBar"])return;
    NSString *name=label(node);
    if(!name.length)name=attr(node,kAXHelpAttribute)?:@"";
    NSString *desc=attr(node,kAXDescriptionAttribute);
    NSString *kind=attr(node,kAXRoleDescriptionAttribute);
    if(![desc isKindOfClass:NSString.class])desc=@"";
    if(!name.length&&[kind isKindOfClass:NSString.class])name=kind;
    if([name isEqual:@"播放"]||[name isEqual:@"暂停播放"])desc=name;
    if([role isEqual:@"AXTextField"]||[kind isEqual:@"文本框"]||[kind isEqual:@"搜索文本栏"]){
        NSString *placeholder=attr(node,kAXPlaceholderValueAttribute);
        if([name containsString:@"搜索"]||[desc containsString:@"搜索"]||[placeholder containsString:@"搜索"]||
           [attr(node,kAXSubroleAttribute) isEqual:@"AXSearchField"])found[@"search"]=(__bridge id)node;
    }
    if([role isEqual:@"AXButton"]||[kind isEqual:@"按钮"]||[desc isEqual:@"播放"]||[desc isEqual:@"暂停播放"]){
        if([name isEqual:@"播放"]||[desc isEqual:@"播放"])found[@"play"]=(__bridge id)node;
        if([name isEqual:@"暂停播放"]||[name isEqual:@"暂停"]||[desc isEqual:@"暂停播放"])found[@"pause"]=(__bridge id)node;
    }
    if(![role isEqual:@"AXTextField"]){
        NSString *line=attr(node,kAXValueAttribute);
        if(![line isKindOfClass:NSString.class]||![line containsString:@"歌曲名"])line=name;
        if(![line containsString:@"歌曲名"])line=desc;
        if([line containsString:@"歌曲名"]&&[line containsString:@"歌手名"])found[@"line"]=line;
    }
    // QQ Music puts its native player and toolbar after the scrolling feed.
    NSArray *children=attr(node,kAXChildrenAttribute);
    if(!children.count&&([role isEqual:@"AXGroup"]||[role isEqual:@"AXWindow"]))children=attr(node,kAXVisibleChildrenAttribute);
    for(id item in children.reverseObjectEnumerator){
        if(found[@"line"]&&found[@"search"]&&(found[@"play"]||found[@"pause"]))break;
        if(*remaining<1)break;
        musicControls((__bridge AXUIElementRef)item,found,depth+1,remaining);
    }
}
static BOOL playerValid(NSDictionary *target,uint64_t epoch){
    return [target[@"bundle"] isEqual:musicBundle]&&od_live(epoch)&&AXIsProcessTrusted()&&front(target);
}
// Edit > Search can put a suggestion popup ahead of the main window.
// Accept only the original, unmoved window in the same foreground process.
static BOOL queryValid(NSDictionary *target,uint64_t epoch){
    if(!od_live(epoch)||!AXIsProcessTrusted()||![target[@"bundle"] isEqual:musicBundle]||
       NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier!=[target[@"pid"] intValue])return NO;
    NSDictionary *current=findWindow(target[@"token"]);
    return [current[@"bounds"] isEqual:target[@"bounds"]]&&[current[@"bundle"] isEqual:musicBundle];
}
// Ask AppKit which window takes mouse input. Transparent overlays can be
// present in the compositing stack while ignoring pointer events.
static BOOL musicResultVisible(NSDictionary *target,CGPoint at){
    NSPoint point=NSMakePoint(at.x,NSMaxY(NSScreen.screens.firstObject.frame)-at.y);
    NSInteger number=[NSWindow windowNumberAtPoint:point belowWindowWithWindowNumber:0];
    if(number==[target[@"id"] integerValue])return YES;
    AXUIElementRef root=AXUIElementCreateSystemWide(),hit=NULL;
    AXUIElementCopyElementAtPosition(root,at.x,at.y,&hit);
    CFRelease(root);
    if(!hit)return NO;
    pid_t pid=0;
    AXUIElementGetPid(hit,&pid);
    id owner=attr(hit,kAXWindowAttribute);
    CFRelease(hit);
    return pid==[target[@"pid"] intValue]&&owner&&CGRectEqualToRect(axBounds((__bridge AXUIElementRef)owner),rect(target));
}
static BOOL musicClick(NSDictionary *target,CGPoint at,int clickState,uint64_t epoch){
    if(!CGRectContainsPoint(rect(target),at)||!od_live(epoch))return NO;
    if(!clickState){
        pid_t actual=0;
        AXUIElementRef root=AXUIElementCreateSystemWide(),hit=NULL;
        AXUIElementCopyElementAtPosition(root,at.x,at.y,&hit);
        CFRelease(root);
        if(!hit)return NO;
        AXUIElementGetPid(hit,&actual);CFRelease(hit);
        if(actual!=[target[@"pid"] intValue])return NO;
    }
    if((clickState&&!musicResultVisible(target,at))||!playerValid(target,epoch))return NO;
    for(int j=0;j<2;j++){
            CGEventRef event=CGEventCreateMouseEvent(NULL,j?kCGEventLeftMouseUp:kCGEventLeftMouseDown,at,kCGMouseButtonLeft);
            CGEventSetIntegerValueField(event,kCGMouseEventClickState,MAX(1,clickState));
            CGEventSetIntegerValueField(event,kCGEventSourceUserData,odInputTag);
            // QQ's web view hit-tests the window-server mouse location.
            if(!j&&!od_live(epoch)){CFRelease(event);return NO;}
            CGEventPost(kCGHIDEventTap,event);
            CFRelease(event);

    }
    return YES;
}
static BOOL musicKey(NSDictionary *target,uint64_t epoch,CGKeyCode code,CGEventFlags flags,NSString *text){
    int pid=[target[@"pid"] intValue];
    if(!(code==kVK_Space?playerValid(target,epoch):queryValid(target,epoch)))return NO;
    for(int i=0;i<2;i++){
        CGEventRef event=CGEventCreateKeyboardEvent(NULL,code,i==0);
        CGEventSetFlags(event,flags);
        CGEventSetIntegerValueField(event,kCGEventSourceUserData,odInputTag);
        if(text.length&&text.length<=96){
            UniChar chars[96];[text getCharacters:chars range:NSMakeRange(0,text.length)];
            CGEventKeyboardSetUnicodeString(event,text.length,chars);
        }
        if(!i&&!od_live(epoch)){CFRelease(event);return NO;}
        if(code==kVK_Return)CGEventPost(kCGHIDEventTap,event);
        else CGEventPostToPid(pid,event);
        CFRelease(event);
    }
    return YES;
}
static BOOL invokeMusicSearch(NSDictionary *target,uint64_t epoch){
    AXUIElementRef app=AXUIElementCreateApplication([target[@"pid"] intValue]);
    id bar=attr(app,kAXMenuBarAttribute);
    CFRelease(app);
    for(id heading in attr((__bridge AXUIElementRef)bar,kAXChildrenAttribute)){
        if(![label((__bridge AXUIElementRef)heading) isEqual:@"编辑"])continue;
        for(id menu in attr((__bridge AXUIElementRef)heading,kAXChildrenAttribute)){
            for(id entry in attr((__bridge AXUIElementRef)menu,kAXChildrenAttribute)){
                AXUIElementRef item=(__bridge AXUIElementRef)entry;
                if([label(item) isEqual:@"搜索"]&&[attr(item,kAXEnabledAttribute) boolValue]&&playerValid(target,epoch))
                    return AXUIElementPerformAction(item,kAXPressAction)==kAXErrorSuccess;
            }
        }
    }
    return NO;
}
// A new Vision pass can take longer than a fixed parking timer.
// Restore once the two presses finish, or when selection is abandoned.
static uint64_t parkedEpoch;
static NSRect originalFrame, parkedFrame;
static void restoreMusicBar(uint64_t epoch){
    if(!parkedEpoch||parkedEpoch!=epoch)return;
    parkedEpoch=0;
    if(NSEqualRects(composer.frame,parkedFrame))[composer setFrameOrigin:originalFrame.origin];
}
static NSDictionary *musicOperation(NSDictionary *r){
    NSString *op=r[@"op"];
    uint64_t epoch=[r[@"epoch"] unsignedLongLongValue];
    if(!AXIsProcessTrusted())return fail(@"已打开 QQ 音乐。请检查「设备控制和数据访问」中的 KiteDive 授权。");
    if(!globalListener)return fail(@"已打开 QQ 音乐。未能监听手动接管，请重启 KiteDive 后再试。");
    NSDictionary *target=r[@"target"];
    if(!target){
        for(NSDictionary *d in windows())if([d[@"bundle"] isEqual:musicBundle]){target=d;break;}
    }
    BOOL dismiss=[op isEqual:@"musicDismissSuggestions"];
    BOOL querying=([op isEqual:@"musicQuery"]&&([r[@"menu"] boolValue]||[r[@"clicked"] boolValue]))||[op isEqual:@"musicSubmit"]||dismiss||[op isEqual:@"musicType"];
    if(!(querying?queryValid(target,epoch):playerValid(target,epoch)))return fail(@"QQ 音乐窗口已改变，已停止。");
    int pid=[target[@"pid"] intValue];
    if(dismiss){
        // Only address QQ's own transient window immediately under its search field.
        for(NSDictionary *w in windows()){
            if([w[@"token"] isEqual:target[@"token"]])break;
            if(![w[@"pid"] isEqual:target[@"pid"]])continue;
            CGRect p=rect(w),b=rect(target);
            if(CGRectGetMinY(p)>CGRectGetMinY(b)+30&&CGRectGetMinY(p)<CGRectGetMinY(b)+115&&
               CGRectContainsRect(b,p)&&p.size.width<b.size.width*0.6&&queryValid(target,epoch))
                if(!musicKey(target,epoch,kVK_Escape,0,nil))return fail(@"搜索窗口已改变。");
            break;
        }
        return @{};
    }
    BOOL second=[op isEqual:@"musicConfirmClick"];
    if(second||[op isEqual:@"musicSelect"]){
        NSDictionary *point=r[@"point"];
        CGPoint p=CGPointMake([point[@"x"] doubleValue],[point[@"y"] doubleValue]);
        if(!CGRectContainsPoint(rect(target),p))return fail(@"结果位置超出 QQ 音乐窗口。");
        NSPoint location=NSMakePoint(p.x,NSMaxY(NSScreen.screens.firstObject.frame)-p.y);
        NSInteger covering=[NSWindow windowNumberAtPoint:location belowWindowWithWindowNumber:0];
        if(!second&&composer.isVisible&&parkedEpoch!=epoch&&
           (covering==composer.windowNumber||(caption&&covering==caption.windowNumber)||
            NSPointInRect(location,NSInsetRect(composer.frame,-3,-3)))){
            NSRect original=composer.frame, bounds=composer.screen.visibleFrame;
            NSPoint parked=NSMakePoint(location.x<NSMidX(bounds)?NSMaxX(bounds)-NSWidth(original)-16:NSMinX(bounds)+16,NSMinY(original));
            originalFrame=original;
            parkedEpoch=epoch;
            [composer setFrameOrigin:parked];
            parkedFrame=composer.frame;
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW,15*NSEC_PER_SEC),dispatch_get_main_queue(),^{
                restoreMusicBar(epoch);
            });
            return @{@"wait":@YES};
        }
        if(!second&&!musicResultVisible(target,p))return @{@"wait":@YES};
        static NSTimeInterval firstPress;
        if(musicClick(target,p,second?2:1,epoch)){
            NSTimeInterval now=NSProcessInfo.processInfo.systemUptime;
            if(!second)firstPress=now;
            return second?@{@"gapMs":@(lround((now-firstPress)*1000))}:@{};
        }
        NSInteger number=[NSWindow windowNumberAtPoint:location belowWindowWithWindowNumber:0];
        NSArray *list=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionIncludingWindow,(CGWindowID)number));
        NSString *owner=list.firstObject[@"kCGWindowOwnerName"];
        if([list.firstObject[@"kCGWindowOwnerPID"] intValue]==getpid()){
            NSWindow *overlay=[NSApp windowWithWindowNumber:number];
            NSLog(@"KiteDive selection hit self: %@ frame=%@ composer=%@ point=%@ layer=%@",NSStringFromClass(overlay.class),NSStringFromRect(overlay.frame),NSStringFromRect(composer.frame),NSStringFromPoint(location),list.firstObject[@"kCGWindowLayer"]);
        }
        return fail(owner.length?[NSString stringWithFormat:@"结果位置被「%@」窗口遮挡。",owner]:@"无法确认结果位置，请检查窗口是否被遮挡。");
    }
    AXUIElementRef app=AXUIElementCreateApplication(pid);
    AXUIElementSetMessagingTimeout(app,0.6);
    id win=attr(app,kAXMainWindowAttribute)?:attr(app,kAXFocusedWindowAttribute);
    for(id candidate in attr(app,kAXWindowsAttribute)){
        if(CGRectEqualToRect(axBounds((__bridge AXUIElementRef)candidate),rect(target))){win=candidate;break;}
    }
    id focus=attr(app,kAXFocusedUIElementAttribute);
    CFRelease(app);
    if(!win)return fail(@"找不到 QQ 音乐主窗口。");
    NSMutableDictionary *items=[NSMutableDictionary dictionary];
    int budget=240;
    musicControls((__bridge AXUIElementRef)win,items,0,&budget);
    if(!items[@"line"]&&!items[@"search"]){
        // Some windows expose toolbar groups through hit testing only.
        CGRect area=rect(target);
        AXUIElementRef root=AXUIElementCreateSystemWide();
        for(int i=1;i<=9&&od_live(epoch);i++){
            AXUIElementRef hit=NULL;
            AXUIElementCopyElementAtPosition(root,area.origin.x+area.size.width*i/10.0,CGRectGetMaxY(area)-35,&hit);
            if(!hit)continue;
            pid_t owner=0;AXUIElementGetPid(hit,&owner);
            if(owner==pid){
                id parent=attr(hit,kAXParentAttribute);
                if(parent&&![attr((__bridge AXUIElementRef)parent,kAXRoleAttribute) isEqual:@"AXWindow"])
                    musicControls((__bridge AXUIElementRef)parent,items,0,&budget);
            }
            CFRelease(hit);
            if(items[@"line"])break;
        }
        CFRelease(root);
    }
    NSString *line=[(items[@"line"]?:@"") stringByReplacingOccurrencesOfString:@"：" withString:@":"];
    NSRange split=[line rangeOfString:@"歌手名:" options:NSBackwardsSearch];
    NSString *artist=@"", *song=@"";
    if(split.location!=NSNotFound&&[line hasPrefix:@"歌曲名:"]&&split.location>=4){
        artist=[[line substringFromIndex:NSMaxRange(split)] stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
        song=[[line substringWithRange:NSMakeRange(4,split.location-4)] stringByTrimmingCharactersInSet:[NSCharacterSet characterSetWithCharactersInString:@" \n\t-–—"]];
    }
    NSString *expected=[r[@"artist"] isKindOfClass:NSString.class]?r[@"artist"]:nil;
    BOOL matches=artist.length&&[songKey(song) isEqual:songKey(r[@"title"])]&&
        (!expected.length||[songKey(artist) isEqual:songKey(expected)]);
    if([op isEqual:@"musicStatus"]){
        // Boxing a C comparison directly emits JSON 0/1, not a boolean.
        BOOL playing=items[@"pause"]!=nil, paused=items[@"play"]!=nil;
        BOOL ready=song.length||items[@"search"];
        return @{@"match":@(matches),@"artist":matches?artist:@"",@"playing":@(playing),@"paused":@(paused),@"ready":@(ready),@"target":target,@"screen":@(CGPreflightScreenCaptureAccess()),@"nodes":@(240-budget),@"buttons":items[@"buttons"]?:@0};
    }
    if(!(querying?queryValid(target,epoch):playerValid(target,epoch)))return fail(@"用户接管。");
    if([op isEqual:@"musicResume"]){
        if(!matches||!items[@"play"]||items[@"pause"])return fail(@"播放器状态已变化。");
        AXUIElementRef play=(__bridge AXUIElementRef)items[@"play"];
        CGRect b=axBounds(play);
        if(CGRectIsEmpty(b))return fail(@"无法定位播放按钮。");
        if(CGRectGetMidY(b)<CGRectGetMaxY(rect(target))-110)return fail(@"播放按钮不在底部控制栏。");
        if(!playerValid(target,epoch))return fail(@"播放器已失去焦点。");
        if(focus&&[attr((__bridge AXUIElementRef)focus,kAXRoleAttribute) isEqual:@"AXOutline"]){
            if(!musicKey(target,epoch,kVK_Space,0,nil))return fail(@"播放器已失去焦点。");
            return @{};
        }
        return musicClick(target,CGPointMake(CGRectGetMidX(b),CGRectGetMidY(b)),0,epoch)?@{}:fail(@"播放按钮未命中。");
    }
    if(!items[@"search"])return fail(@"未能识别 QQ 音乐搜索框。");
    CGRect box=axBounds((__bridge AXUIElementRef)items[@"search"]);
    if(CGRectIsEmpty(box))return fail(@"搜索框不可见。");
    if([op isEqual:@"musicSearch"]){
        if(!CGPreflightScreenCaptureAccess())return fail(@"识别搜索结果需要允许屏幕录制。");
        if(CGRectGetMidY(box)>CGRectGetMinY(rect(target))+100)return fail(@"搜索框位置异常。");
        if(musicClick(target,CGPointMake(CGRectGetMidX(box),CGRectGetMidY(box)),0,epoch))return @{@"clicked":@YES};
        if(invokeMusicSearch(target,epoch))return @{@"menu":@YES};
        return fail(@"搜索框被遮挡。");
    }
    if([op isEqual:@"musicQuery"]||[op isEqual:@"musicType"]){
        if(!CGPreflightScreenCaptureAccess())return fail(@"识别搜索结果需要允许屏幕录制。");
        AXUIElementRef field=(__bridge AXUIElementRef)items[@"search"];
        AXUIElementRef current=(__bridge AXUIElementRef)focus;
        if(secure(field)||(current&&secure(current)))return fail(@"无法确认搜索框焦点。");
        CGRect focused=axBounds(current);
        BOOL exact=[attr(field,kAXFocusedAttribute) boolValue]||
            (current&&CFEqual(current,field))||
            (CGRectIntersectsRect(box,focused)&&focused.size.width<=box.size.width+24&&
            [attr(current,kAXRoleAttribute) isEqual:@"AXTextField"]);
        // QQ's custom editor sometimes has no focused AX node. Verify the
        // clicked search control or its suggestion panel before typing.
        if(!exact){
            NSString *role=attr(current,kAXRoleAttribute);
            BOOL suggestions=NO;
            for(NSDictionary *w in windows()){
                if([w[@"token"] isEqual:target[@"token"]])break;
                if(![w[@"pid"] isEqual:target[@"pid"]])continue;
                CGRect popup=rect(w);
                if(CGRectGetMinY(popup)>=CGRectGetMinY(box)-10&&CGRectGetMinY(popup)<CGRectGetMaxY(box)+60&&
                   CGRectGetMinX(popup)<CGRectGetMaxX(box)&&CGRectGetMaxX(popup)>CGRectGetMinX(box))suggestions=YES;
            }
            if([role isEqual:@"AXTextField"]||[role isEqual:@"AXTextArea"]||
               !querying||(!suggestions&&!([r[@"clicked"] boolValue]&&!current)&&
                ([op isEqual:@"musicType"]||!invokeMusicSearch(target,epoch))))
                return fail(@"搜索框没有获得焦点，已停止。");
        }
        if(!queryValid(target,epoch))return fail(@"已取消。");
        if([op isEqual:@"musicType"]){
            if(!musicKey(target,epoch,0,0,r[@"title"]))return fail(@"输入前焦点已改变。");
            return @{};
        }
        if(!musicKey(target,epoch,kVK_ANSI_A,kCGEventFlagMaskCommand,nil))return fail(@"已取消全选。");
        return @{};
    }
    if([op isEqual:@"musicSubmit"]){
        if(!queryValid(target,epoch)||(focus&&secure((__bridge AXUIElementRef)focus)))return fail(@"搜索窗口已改变。");
        if(!musicKey(target,epoch,kVK_Return,0,nil))return fail(@"已取消提交。");
        return @{};
    }
    return fail(@"播放器操作不可用。");
}
// Read the elapsed counter in the player footer, excluding track duration.
// Only a numeric timestamp leaves the native layer.
static NSDictionary *musicFrame(NSDictionary *r){
    NSDictionary *t=r[@"target"];
    uint64_t epoch=[r[@"epoch"] unsignedLongLongValue];
    if(!playerValid(t,epoch))return fail(@"播放器已失去焦点。");
    BOOL clock=[r[@"op"] isEqual:@"musicClock"];
    NSDictionary *frame=captureRegion(t,epoch,YES,clock);
    if(frame[@"error"])return frame;
    if(!clock)return @{@"image":frame[@"image"],@"target":@{@"bounds":t[@"bounds"]},
        @"title":r[@"title"],@"artist":r[@"artist"]?:NSNull.null};
    NSBitmapImageRep *strip=frame[@"footer"];
    NSData *png=[strip representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
    if(!png.length)return fail(@"无法读取播放进度。");
    return @{@"image":[png base64EncodedStringWithOptions:0],@"clock":@YES};
}
static NSDictionary *musicClock(NSDictionary *r){
    NSData *png=[[NSData alloc]initWithBase64EncodedString:r[@"image"] options:0];
    NSBitmapImageRep *strip=[[NSBitmapImageRep alloc]initWithData:png];
    if(!strip)return @{};
    size_t w=strip.pixelsWide,h=strip.pixelsHigh;
    CGColorSpaceRef gray=CGColorSpaceCreateDeviceGray();
    CGContextRef ctx=CGBitmapContextCreate(NULL,2*w,2*h,8,0,gray,kCGImageAlphaNone);
    CGColorSpaceRelease(gray);
    if(!ctx)return @{};
    CGContextSetInterpolationQuality(ctx,kCGInterpolationHigh);
    CGContextDrawImage(ctx,CGRectMake(0,0,2*w,2*h),strip.CGImage);
    CGImageRef image=CGBitmapContextCreateImage(ctx);
    CGContextRelease(ctx);
    if(!image)return @{};
    VNRecognizeTextRequest *req=[VNRecognizeTextRequest new];
    req.revision=VNRecognizeTextRequestRevision2;
    req.recognitionLanguages=@[@"en-US"];
    req.recognitionLevel=VNRequestTextRecognitionLevelAccurate;
    req.usesLanguageCorrection=NO;
    req.minimumTextHeight=.06;
    VNImageRequestHandler *handler=[[VNImageRequestHandler alloc]initWithCGImage:image options:@{}];
    CGImageRelease(image);
    if(![handler performRequests:@[req] error:nil]){
        // The coordinator will sample the clock again on a fresh frame.
        return @{@"ocrError":@"计时识别失败"};
    }
    for(VNRecognizedTextObservation *o in req.results){
        NSString *v=[[[o topCandidates:1].firstObject.string stringByReplacingOccurrencesOfString:@" " withString:@""] stringByReplacingOccurrencesOfString:@"：" withString:@":"];
        NSRange time=[v rangeOfString:@"(?<![0-9])[0-9]{1,3}:[0-5][0-9](?![0-9])" options:NSRegularExpressionSearch];
        if(v.length&&time.location!=NSNotFound){
            v=[v substringWithRange:time];
            NSArray *parts=[v componentsSeparatedByString:@":"];
            return @{@"elapsed":@([parts[0] intValue]*60+[parts[1] intValue])};
        }
    }
    return @{};
}
// Re-read only the small label directly below this title. The artist card
// and other rows must never supply an artist for a blank label.
static NSString *musicArtistLabel(NSBitmapImageRep *page, CGRect area, double left, double y){
    double sx=page.pixelsWide/area.size.width,sy=page.pixelsHigh/area.size.height;
    CGRect crop=CGRectIntegral(CGRectMake((left*area.size.width-5)*sx,
        (y*area.size.height+10)*sy,MIN(210.,(.54-left)*area.size.width)*sx,23*sy));
    if(CGRectIsEmpty(crop))return nil;
    CGImageRef image=CGImageCreateWithImageInRect(page.CGImage,crop);
    if(!image)return nil;
    VNRecognizeTextRequest *req=[VNRecognizeTextRequest new];
    req.revision=VNRecognizeTextRequestRevision2;
    req.recognitionLanguages=@[@"zh-Hans",@"en-US"];
    req.usesLanguageCorrection=NO;
    VNImageRequestHandler *reader=[[VNImageRequestHandler alloc]initWithCGImage:image options:@{}];
    CGImageRelease(image);
    if(![reader performRequests:@[req] error:nil]||req.results.count!=1)return nil;
    VNRecognizedTextObservation *label=req.results.firstObject;
    VNRecognizedText *text=[label topCandidates:1].firstObject;
    if(text.confidence<0.5||CGRectGetMinX(label.boundingBox)*crop.size.width/sx>15)return nil;
    return songKey(text.string);
}
static NSDictionary *musicLocate(NSDictionary *r){
    NSDictionary *target=r[@"target"];
    NSData *bytes=[[NSData alloc]initWithBase64EncodedString:r[@"image"] options:0];
    VNRecognizeTextRequest *request=[VNRecognizeTextRequest new];
    request.revision=VNRecognizeTextRequestRevision2;
    request.recognitionLanguages=@[@"zh-Hans",@"en-US"];
    request.recognitionLevel=VNRequestTextRecognitionLevelAccurate;
    request.usesLanguageCorrection=NO;
    VNImageRequestHandler *handler=[[VNImageRequestHandler alloc]initWithData:bytes options:@{}];
    NSError *error=nil;
    if(![handler performRequests:@[request] error:&error]){
        return @{@"ocrError":[NSString stringWithFormat:@"%@ %ld",error.domain,(long)error.code]};
    }
    CGRect area=rect(target);
    NSString *key=songKey(r[@"title"]);
    // Limit candidates to a result row beneath a visible Song/Artist column heading.
    double top=0,album=0,duration=0;
    for(VNRecognizedTextObservation *o in request.results){
        NSString *value=songKey([o topCandidates:1].firstObject.string);
        double y=1-CGRectGetMidY(o.boundingBox);
        if([value containsString:@"歌名"]&&[value containsString:@"歌手"])top=1-CGRectGetMinY(o.boundingBox);
        if([value isEqual:@"专辑"]&&CGRectGetMidX(o.boundingBox)>0.55)album=y;
        if([value isEqual:@"时长"]&&CGRectGetMidX(o.boundingBox)>0.7)duration=y;
    }
    if(!top&&album&&duration&&fabs(album-duration)<0.02)top=album;
    if(top<=0)return @{@"found":@NO};
    NSString *expected=[r[@"artist"] isKindOfClass:NSString.class]?songKey(r[@"artist"]):nil;
    // The artist card above the table can distinguish an exact title when
    // the small "original" badge is unreadable. Require a matching row too.
    NSString *featured=nil;
    for(VNRecognizedTextObservation *o in request.results){
        VNRecognizedText *t=[o topCandidates:1].firstObject;
        if(1-CGRectGetMidY(o.boundingBox)>=top||t.confidence<0.5)continue;
        NSString *v=songKey(t.string);
        if([v hasPrefix:@"歌手:"]&&v.length>3)featured=[v substringFromIndex:3];
    }
    NSMutableArray *rows=[NSMutableArray array];
    NSBitmapImageRep *page=nil;
    for(VNRecognizedTextObservation *o in request.results){
        VNRecognizedText *text=[o topCandidates:1].firstObject;
        double x=CGRectGetMidX(o.boundingBox),y=1-CGRectGetMidY(o.boundingBox);
        NSString *value=songKey(text.string);
        NSRange title=[text.string rangeOfString:r[@"title"] options:NSCaseInsensitiveSearch];
        if(![value isEqual:key]&&title.location==0){
            NSString *tail=[value substringFromIndex:MIN(key.length,value.length)];
            if([tail hasPrefix:@"vip"]||[tail hasPrefix:@"原唱"]){
                VNRectangleObservation *part=[text boundingBoxForRange:title error:nil];
                if(part){x=CGRectGetMidX(part.boundingBox);value=key;}
            }
        }
        if(text.confidence<=0.5||![value isEqual:key]||x<=0.18||x>=0.54||y<=top||y>=0.86)continue;
        BOOL original=[text.string containsString:@"原唱"];
        NSString *artist=@"";
        for(VNRecognizedTextObservation *cell in request.results){
            double cx=CGRectGetMidX(cell.boundingBox),cy=1-CGRectGetMidY(cell.boundingBox);
            double dy=(cy-y)*area.size.height;
            double dx=(CGRectGetMinX(cell.boundingBox)-CGRectGetMinX(o.boundingBox))*area.size.width;
            BOOL stacked=dy>=12&&dy<=32&&fabs(dx)<12&&cx<0.54;
            BOOL adjacent=fabs(dy)<=10&&cx>x;
            if(!stacked&&!adjacent)continue;
            VNRecognizedText *candidate=[cell topCandidates:1].firstObject;
            if(candidate.confidence<0.5)continue;
            NSString *name=songKey(candidate.string);
            if(adjacent&&cx<0.54&&[name isEqual:@"原唱"])original=YES;
            if(stacked||(adjacent&&cx>=0.48&&cx<0.67&&([name isEqual:expected]||[name isEqual:featured])))artist=name;
        }
        if(!artist.length){
            if(!page)page=[[NSBitmapImageRep alloc]initWithData:bytes];
            NSString *local=musicArtistLabel(page,area,CGRectGetMinX(o.boundingBox),y);
            if(local.length)artist=local;
        }
        if(expected.length&&![artist isEqual:expected])continue;
        [rows addObject:@{@"found":@YES,@"artist":artist,@"original":@(original),
            @"x":@(area.origin.x+area.size.width*x),@"y":@(area.origin.y+area.size.height*y)}];
    }
    if(!rows.count)return @{@"found":@NO};
    if(rows.count==1)return rows.firstObject;
    // Vision observation order is not QQ's display order.
    [rows sortUsingComparator:^NSComparisonResult(NSDictionary *a,NSDictionary *b){
        return [a[@"y"] compare:b[@"y"]];
    }];
    return @{@"candidates":rows,@"featured":featured?:@""};
}

// All mutations run on the main queue. Each named step is unique per task.
// Only an explicit pre-press obstruction can return its reservation.
static NSDictionary *dispatchMusic(NSDictionary *request){
    static uint64_t generation;
    static NSMutableSet<NSString *> *claimed;
    uint64_t epoch=[request[@"epoch"] unsignedLongLongValue];
    NSString *step=request[@"op"];
    if([step isEqual:@"musicStatus"])return musicOperation(request);
    if(!od_live(epoch))return fail(@"任务已取消。");
    if(epoch!=generation){generation=epoch;claimed=[NSMutableSet set];}
    if([claimed containsObject:step])return fail(@"该操作已提交，不重复执行。");
    if([step isEqual:@"musicConfirmClick"]&&![claimed containsObject:@"musicSelect"])return fail(@"选曲步骤无效。");
    [claimed addObject:step];
    NSDictionary *result=musicOperation(request);
    if([result[@"wait"] boolValue])[claimed removeObject:step];
    return result;
}
