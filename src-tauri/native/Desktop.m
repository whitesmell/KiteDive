#import <AppKit/AppKit.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#import <Carbon/Carbon.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <Security/Security.h>
#import <Speech/Speech.h>
#import <AVFoundation/AVFoundation.h>
#import <QuartzCore/QuartzCore.h>
#import <stdatomic.h>
#import <dlfcn.h>
#import <unistd.h>

#define OD_AX_TIMEOUT_SEC 0.4f
#define OD_SETTLE_WAIT_MS 100
#define OD_SETTLE_MAX_SEC 0.15
#define OD_SETTLE_DRIFT_PX 2.0

extern void od_event(int event);
extern bool od_live(uint64_t epoch);
static BOOL isSecureInputActive(void){return IsSecureEventInputEnabled()?YES:NO;}
static NSWindow *composer;
static NSPanel *caption;
static _Atomic NSInteger composerWinNum, captionWinNum, markerWinNum;
static void showCaption(NSString *note,BOOL working){
    if(caption){[composer removeChildWindow:caption];[caption orderOut:nil];caption=nil;atomic_store_explicit(&captionWinNum,0,memory_order_relaxed);}
    if(!note.length||!composer.isVisible)return;
    NSTextField *label=[NSTextField wrappingLabelWithString:note];
    label.font=[NSFont systemFontOfSize:12 weight:NSFontWeightMedium];
    label.alignment=NSTextAlignmentCenter;
    NSSize ideal=[label.cell cellSizeForBounds:NSMakeRect(0,0,326,180)];
    CGFloat w=MIN(362,ceil(ideal.width)+28+(working?18:0)),h=MAX(28,ceil(ideal.height)+12);
    NSRect frame=NSMakeRect(round(NSMidX(composer.frame)-w/2),NSMinY(composer.frame)-h-6,w,h);
    NSRect screen=composer.screen.visibleFrame;
    frame.origin.x=MAX(NSMinX(screen)+4,MIN(frame.origin.x,NSMaxX(screen)-w-4));
    caption=[[NSPanel alloc] initWithContentRect:frame styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel backing:NSBackingStoreBuffered defer:NO];
    caption.hidesOnDeactivate=NO;caption.opaque=NO;caption.backgroundColor=NSColor.clearColor;
    caption.ignoresMouseEvents=YES;caption.hasShadow=YES;caption.sharingType=NSWindowSharingNone;
    atomic_store_explicit(&captionWinNum,caption.windowNumber,memory_order_relaxed);
    NSVisualEffectView *glass=[[NSVisualEffectView alloc]initWithFrame:NSMakeRect(0,0,w,h)];
    glass.material=NSVisualEffectMaterialPopover;glass.state=NSVisualEffectStateActive;
    glass.wantsLayer=YES;glass.layer.cornerRadius=14;glass.layer.masksToBounds=YES;
    glass.layer.borderColor=[NSColor.separatorColor colorWithAlphaComponent:0.32].CGColor;glass.layer.borderWidth=0.6;
    caption.contentView=glass;
    if(working){
        NSProgressIndicator *spin=[[NSProgressIndicator alloc]initWithFrame:NSMakeRect(10,h/2-7,14,14)];
        spin.style=NSProgressIndicatorStyleSpinning;spin.controlSize=NSControlSizeSmall;
        [glass addSubview:spin];[spin startAnimation:nil];
    }
    label.frame=NSMakeRect(working?28:10,6,w-(working?38:20),h-12);
    [glass addSubview:label];
    [composer addChildWindow:caption ordered:NSWindowAbove];[caption orderFrontRegardless];
}
static NSPanel *marker;
static NSStatusItem *statusItem;
static EventHotKeyRef shortcut;
static id globalListener, localListener;
static double lastEscape;
static NSDictionary *markedTarget;
static uint64_t markedEpoch;
// Stable Keychain service shared with pre-rename builds.
static NSString *const service=@"app.opendive.desktop.gateway";
static NSDictionary *fail(NSString *why){return @{@"error":why};}
static NSDictionary *mainCall(NSDictionary *(^work)(void)){
    if([NSThread isMainThread])return work();
    __block NSDictionary *result;
    dispatch_sync(dispatch_get_main_queue(),^{result=work();});
    return result;
}
static NSDictionary *keyQuery(NSString *base){
    return @{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,
        (__bridge id)kSecAttrService:service,(__bridge id)kSecAttrAccount:base};
}
static NSDictionary *readKey(NSString *base){
    NSMutableDictionary *query=[keyQuery(base) mutableCopy];
    query[(__bridge id)kSecReturnData]=@YES;
    CFTypeRef value=NULL;
    if(SecItemCopyMatching((__bridge CFDictionaryRef)query,&value)!=errSecSuccess)return @{@"key":@""};
    return @{@"key":[[NSString alloc]initWithData:CFBridgingRelease(value) encoding:NSUTF8StringEncoding]?:@""};
}
static NSDictionary *hasKey(NSString *base){
    if(![base isKindOfClass:NSString.class]||!base.length)return @{@"has":@NO};
    NSMutableDictionary *query=[keyQuery(base) mutableCopy];
    query[(__bridge id)kSecReturnData]=@NO;
    // Check item existence without requesting secret data.
    query[(__bridge id)kSecMatchLimit]=(__bridge id)kSecMatchLimitOne;
    query[(__bridge id)kSecReturnAttributes]=@YES;
    CFTypeRef attrs=NULL;
    OSStatus s=SecItemCopyMatching((__bridge CFDictionaryRef)query,&attrs);
    if(attrs)CFRelease(attrs);
    return @{@"has":@(s==errSecSuccess)};
}
static NSDictionary *clearKey(NSString *base){
    if(![base isKindOfClass:NSString.class]||!base.length)return @{@"cleared":@YES};
    OSStatus s=SecItemDelete((__bridge CFDictionaryRef)keyQuery(base));
    if(s==errSecItemNotFound)s=errSecSuccess;
    return s==errSecSuccess?@{@"cleared":@YES}:fail(@"无法清除钥匙串密钥。");
}
static NSDictionary *promptKey(NSString *base){
    NSAlert *alert=[NSAlert new];
    alert.messageText=@"设置网关 API 密钥";
    alert.informativeText=[NSString stringWithFormat:@"保存在本机钥匙串，仅对 %@ 生效。留空保存可移除此密钥。",base];
    NSSecureTextField *field=[[NSSecureTextField alloc]initWithFrame:NSMakeRect(0,0,290,28)];
    alert.accessoryView=field;
    [alert addButtonWithTitle:@"保存"];
    [alert addButtonWithTitle:@"取消"];
    [alert.window setInitialFirstResponder:field];
    if([alert runModal]!=NSAlertFirstButtonReturn)return @{};
    NSMutableDictionary *query=[keyQuery(base) mutableCopy];
    NSData *secret=[field.stringValue dataUsingEncoding:NSUTF8StringEncoding];
    OSStatus s;
    if(!secret.length){s=SecItemDelete((__bridge CFDictionaryRef)query);if(s==errSecItemNotFound)s=0;}
    else{
        NSDictionary *update=@{(__bridge id)kSecValueData:secret};
        s=SecItemUpdate((__bridge CFDictionaryRef)query,(__bridge CFDictionaryRef)update);
        if(s==errSecItemNotFound){[query addEntriesFromDictionary:update];s=SecItemAdd((__bridge CFDictionaryRef)query,NULL);}
    }
    return s==0?@{@"saved":@YES}:fail(@"无法更新钥匙串。");
}

// Quartz coordinates have a top-left origin. Never export the screen list to the model.
static NSArray *windows(void){
    NSArray *list=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly|kCGWindowListExcludeDesktopElements,kCGNullWindowID));
    NSMutableArray *out=[NSMutableArray array];
    for(NSDictionary *d in list){
        int pid=[d[@"kCGWindowOwnerPID"] intValue];
        if(pid==getpid()||[d[@"kCGWindowLayer"] intValue]!=0||[d[@"kCGWindowAlpha"] doubleValue]<0.1)continue;
        NSDictionary *b=d[@"kCGWindowBounds"];
        if([b[@"Width"] intValue]<150||[b[@"Height"] intValue]<70)continue;
        NSRunningApplication *app=[NSRunningApplication runningApplicationWithProcessIdentifier:pid];
        if(!app||app.activationPolicy!=NSApplicationActivationPolicyRegular)continue;
        NSString *bundle=app.bundleIdentifier?:@"";
        if([@[@"com.apple.keychainaccess",@"com.apple.Passwords",@"com.apple.systempreferences",@"com.apple.loginwindow"] containsObject:bundle])continue;
        NSString *title=d[@"kCGWindowName"]?:@"";
        if([title rangeOfString:@"password|密码|支付|验证码|登录|sign in|payment" options:NSRegularExpressionSearch|NSCaseInsensitiveSearch].location!=NSNotFound)continue;
        NSNumber *wid=d[@"kCGWindowNumber"];
        NSString *token=[NSString stringWithFormat:@"%d-%@-%.3f",pid,wid,app.launchDate.timeIntervalSince1970];
        [out addObject:@{@"token":token,@"pid":@(pid),@"id":wid,@"app":app.localizedName?:@"App",@"title":title,@"bundle":bundle,@"bounds":b}];
    }
    return out;
}
static NSDictionary *findWindow(NSString *token){
    for(NSDictionary *d in windows())if([d[@"token"] isEqual:token])return d;
    return nil;
}
static BOOL front(NSDictionary *target){
    if(!target||NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier!=[target[@"pid"] intValue])return NO;
    for(NSDictionary *d in windows())if([d[@"pid"] isEqual:target[@"pid"]])return [d[@"token"] isEqual:target[@"token"]] && [d[@"bounds"] isEqual:target[@"bounds"]];
    return NO;
}
static CGRect rect(NSDictionary *d){
    NSDictionary *b=d[@"bounds"];
    return CGRectMake([b[@"X"] doubleValue],[b[@"Y"] doubleValue],[b[@"Width"] doubleValue],[b[@"Height"] doubleValue]);
}
static BOOL isAXElement(id obj){
    return obj && CFGetTypeID((__bridge CFTypeRef)obj)==AXUIElementGetTypeID();
}
static id attr(AXUIElementRef e,CFStringRef name){
    if(!e||CFGetTypeID(e)!=AXUIElementGetTypeID())return nil;
    CFTypeRef value=NULL;
    if(AXUIElementCopyAttributeValue(e,name,&value))return nil;
    return CFBridgingRelease(value);
}
static NSString *label(AXUIElementRef e){
    id v=attr(e,kAXTitleAttribute);
    if(![v isKindOfClass:NSString.class]||![v length])v=attr(e,kAXDescriptionAttribute);
    return [v isKindOfClass:NSString.class]?v:@"";
}
static BOOL isSecureElementInfo(NSString *role,NSString *subrole,NSString *name){
    if([role isEqual:@"AXSecureTextField"]||[subrole isEqual:@"AXSecureTextField"])return YES;
    if(!name.length)return NO;
    return [name rangeOfString:@"password|passwd|passcode|pin|secret|token|cvv|密码|验证码|卡号|口令" options:NSRegularExpressionSearch|NSCaseInsensitiveSearch].location!=NSNotFound;
}
static BOOL secure(AXUIElementRef e){
    if(!e)return NO;
    id role=attr(e,kAXRoleAttribute);
    id subrole=attr(e,kAXSubroleAttribute);
    return isSecureElementInfo([role isKindOfClass:NSString.class]?role:nil,
                               [subrole isKindOfClass:NSString.class]?subrole:nil,
                               label(e));
}
static BOOL isOwnProcessWindow(SCWindow *win){
    if(!win)return NO;
    if(win.owningApplication.processID==getpid())return YES;
    CGWindowID wid=win.windowID;
    NSInteger cWin=atomic_load_explicit(&composerWinNum,memory_order_relaxed);
    NSInteger capWin=atomic_load_explicit(&captionWinNum,memory_order_relaxed);
    NSInteger mWin=atomic_load_explicit(&markerWinNum,memory_order_relaxed);
    return (cWin>0 && wid==(CGWindowID)cWin) ||
           (capWin>0 && wid==(CGWindowID)capWin) ||
           (mWin>0 && wid==(CGWindowID)mWin);
}
static CGRect axBounds(AXUIElementRef e){
    id pos=attr(e,kAXPositionAttribute), sz=attr(e,kAXSizeAttribute);
    CGRect r=CGRectZero;
    if(pos && sz && CFGetTypeID((__bridge CFTypeRef)pos)==AXValueGetTypeID() && CFGetTypeID((__bridge CFTypeRef)sz)==AXValueGetTypeID()){
        AXValueGetValue((__bridge AXValueRef)pos,kAXValueCGPointType,&r.origin);
        AXValueGetValue((__bridge AXValueRef)sz,kAXValueCGSizeType,&r.size);
    }
    return r;
}
static NSString *truncateLabel(NSString *s,NSUInteger maxLen){
    if(!s.length||s.length<=maxLen)return s?:@"";
    NSRange r=[s rangeOfComposedCharacterSequenceAtIndex:maxLen];
    NSUInteger cut=r.location;
    if(cut==0&&maxLen>0)cut=maxLen;
    return [s substringToIndex:cut];
}
static NSString *disambiguatedControlName(NSString *parentTitle,NSString *name){
    NSCharacterSet *ws=NSCharacterSet.whitespaceAndNewlineCharacterSet;
    NSString *nm=[name isKindOfClass:NSString.class]?[name stringByTrimmingCharactersInSet:ws]:@"";
    if(!nm.length)return @"";
    NSString *nmTrunc=truncateLabel(nm,44);
    NSString *pt=[parentTitle isKindOfClass:NSString.class]?[parentTitle stringByTrimmingCharactersInSet:ws]:@"";
    if(!pt.length||isSecureElementInfo(nil,nil,pt)||[pt isEqualToString:nm])return nmTrunc;
    NSString *ptTrunc=truncateLabel(pt,24);
    if(!ptTrunc.length||[ptTrunc isEqualToString:nmTrunc])return nmTrunc;
    return truncateLabel([NSString stringWithFormat:@"%@ > %@",ptTrunc,nmTrunc],72);
}
static NSString *parentContainerTitle(AXUIElementRef e){
    if(!e)return nil;
    id cur=(__bridge id)e;
    NSCharacterSet *ws=NSCharacterSet.whitespaceAndNewlineCharacterSet;
    for(int hop=0;hop<3;hop++){
        id parent=attr((__bridge AXUIElementRef)cur,kAXParentAttribute);
        if(!isAXElement(parent)||parent==cur||[parent isEqual:cur])break;
        AXUIElementRef parentRef=(__bridge AXUIElementRef)parent;
        if(!secure(parentRef)){
            NSString *title=[label(parentRef) stringByTrimmingCharactersInSet:ws];
            if(title.length&&!isSecureElementInfo(nil,nil,title))return title;
        }
        cur=parent;
    }
    return nil;
}
static BOOL boundsSettled(CGRect before,CGRect after){
    if(CGRectIsEmpty(before)||CGRectIsEmpty(after))return NO;
    return fabs(before.origin.x-after.origin.x)<=OD_SETTLE_DRIFT_PX &&
           fabs(before.origin.y-after.origin.y)<=OD_SETTLE_DRIFT_PX &&
           fabs(before.size.width-after.size.width)<=OD_SETTLE_DRIFT_PX &&
           fabs(before.size.height-after.size.height)<=OD_SETTLE_DRIFT_PX;
}
static BOOL verifyTargetSettled(AXUIElementRef targetElem,NSDictionary *target,uint64_t epoch,BOOL checkPoint,CGPoint p){
    if(!targetElem)return NO;
    CGRect beforeBounds=axBounds(targetElem);
    if(CGRectIsEmpty(beforeBounds))return NO;
    if(checkPoint&&!CGRectContainsPoint(beforeBounds,p))return NO;
    CFAbsoluteTime t0=CFAbsoluteTimeGetCurrent();
    usleep(OD_SETTLE_WAIT_MS*1000);
    if(CFAbsoluteTimeGetCurrent()-t0>OD_SETTLE_MAX_SEC)return NO;
    if(!od_live(epoch)||isSecureInputActive()||!front(target)||secure(targetElem))return NO;
    CGRect afterBounds=axBounds(targetElem);
    if(!boundsSettled(beforeBounds,afterBounds))return NO;
    if(checkPoint&&!CGRectContainsPoint(afterBounds,p))return NO;
    return YES;
}
static BOOL scanControls(AXUIElementRef e,NSMutableArray *out,int *remaining,int depth,CGRect area,double factor,CFAbsoluteTime deadline,BOOL *timedOut,BOOL *truncated){
    if(!e)return YES;
    if(*remaining<=0||depth>9){
        if(truncated)*truncated=YES;
        return YES;
    }
    --*remaining;
    if(CFAbsoluteTimeGetCurrent()>=deadline){
        if(timedOut)*timedOut=YES;
        return NO;
    }
    NSString *role=attr(e,kAXRoleAttribute);
    if([role isEqual:@"AXSecureTextField"]||
       (([role isEqual:@"AXTextField"]||[role isEqual:@"AXTextArea"]||[role isEqual:@"AXComboBox"])&&secure(e)))return NO;
    if(out&&[@[@"AXButton",@"AXColumn",@"AXRadioButton",@"AXCheckBox",@"AXPopUpButton"] containsObject:role?:@""]){
        NSString *rawName=label(e);
        CGRect b=axBounds(e);
        if(rawName.length && rawName.length<45 && !isSecureElementInfo(role,nil,rawName) && CGRectContainsRect(area,b) && !CGRectIsEmpty(b)){
            NSString *name=disambiguatedControlName(parentContainerTitle(e),rawName);
            if(name.length)
                [out addObject:@{@"role":role,@"name":name,@"x":@(lround((CGRectGetMidX(b)-area.origin.x)*factor)),@"y":@(lround((CGRectGetMidY(b)-area.origin.y)*factor))}];
        }
    }
    if([role isEqual:@"AXRow"]||[role isEqual:@"AXTextArea"])return YES;
    NSArray *children=attr(e,kAXChildrenAttribute);
    for(id child in children){
        if(*remaining<=0){
            if(truncated)*truncated=YES;
            break;
        }
        if(CFAbsoluteTimeGetCurrent()>=deadline){
            if(timedOut)*timedOut=YES;
            return NO;
        }
        if(!scanControls((__bridge AXUIElementRef)child,out,remaining,depth+1,area,factor,deadline,timedOut,truncated))return NO;
    }
    return YES;
}
static NSDictionary *readFinderSortEvidence(AXUIElementRef win,CFAbsoluteTime deadline){
    if(!win)return @{@"sortColumn":@"",@"sortDirection":@""};
    NSMutableArray *queue=[NSMutableArray arrayWithObject:(__bridge id)win];
    NSUInteger idx=0;
    int remaining=60;
    while(idx<queue.count && remaining>0){
        if(CFAbsoluteTimeGetCurrent()>=deadline)break;
        id nodeObj=queue[idx++];
        if(!isAXElement(nodeObj))continue;
        remaining--;
        AXUIElementRef node=(__bridge AXUIElementRef)nodeObj;
        NSString *role=attr(node,kAXRoleAttribute);
        if([role isEqual:@"AXColumn"]||[role isEqual:@"AXButton"]){
            id sortVal=attr(node,kAXSortDirectionAttribute);
            if([sortVal isKindOfClass:NSString.class]){
                NSString *dir=(NSString *)sortVal;
                if([dir isEqualToString:@"AXAscendingSortDirection"]||[dir isEqualToString:@"AXDescendingSortDirection"]){
                    NSString *col=label(node);
                    if(!col.length){
                        id hdr=attr(node,kAXHeaderAttribute);
                        if(isAXElement(hdr))col=label((__bridge AXUIElementRef)hdr);
                    }
                    if(col.length && !isSecureElementInfo(role,nil,col)){
                        return @{@"sortColumn":truncateLabel(col,64),@"sortDirection":dir};
                    }
                }
            }
        }
        if([role isEqual:@"AXRow"]||[role isEqual:@"AXTextArea"]||secure(node))continue;
        if([role isEqual:@"AXOutline"]||[role isEqual:@"AXTable"]){
            NSArray *cols=attr(node,kAXColumnsAttribute);
            if([cols isKindOfClass:NSArray.class]){
                for(id c in cols){
                    if(queue.count>=240)break;
                    [queue addObject:c];
                }
            }
        }
        NSArray *children=attr(node,kAXChildrenAttribute);
        if([children isKindOfClass:NSArray.class]){
            for(id child in children){
                if(queue.count>=240)break;
                [queue addObject:child];
            }
        }
    }
    return @{@"sortColumn":@"",@"sortDirection":@""};
}
static NSDictionary *captureRegion(NSDictionary *target,uint64_t epoch,BOOL localMusic,BOOL clockOnly){
    if(!od_live(epoch))return fail(@"已取消。");
    if(isSecureInputActive())return fail(@"检测到系统安全输入模式，已停止采集。");
    if([target[@"pid"] intValue]==getpid())return fail(@"不能采集应用自身窗口。");
    if(!CGPreflightScreenCaptureAccess())return fail(@"请允许屏幕录制后重新打开 KiteDive。");
    if(!front(target))return fail(@"目标窗口未在最前方，或位置已改变。请重新选择。");
    CGRect area=rect(target);
    double scale=MIN(1.5,1440.0/MAX(area.size.width,area.size.height));
    // Preserve small artist labels for the local row-level Vision pass.
    if(localMusic)scale=MIN(2.0,2560.0/MAX(area.size.width,area.size.height));
    if(clockOnly)scale=2.;
    int w=MAX(1,lround(area.size.width*scale)),h=MAX(1,lround(area.size.height*scale));
    NSMutableArray *controls=[NSMutableArray array];
    BOOL blankEditor=NO;
    BOOL axChecked=AXIsProcessTrusted();
    BOOL controlsTruncated=NO;
    NSString *editorText=@"";
    NSString *sortColumn=@"";
    NSString *sortDirection=@"";
    if(axChecked){
        AXUIElementRef root=AXUIElementCreateApplication([target[@"pid"] intValue]);
        AXUIElementSetMessagingTimeout(root,0.25);
        id focus=attr(root,kAXFocusedUIElementAttribute);
        if(focus&&secure((__bridge AXUIElementRef)focus)){
            CFRelease(root);
            return fail(@"检测到敏感输入区域，已停止采集。");
        }
        if([target[@"bundle"] isEqual:@"com.apple.TextEdit"] && focus){
            AXUIElementRef text=(__bridge AXUIElementRef)focus;
            if(!secure(text) && [attr(text,kAXRoleAttribute) isEqual:@"AXTextArea"]){
                id val=attr(text,kAXValueAttribute);
                if([val isKindOfClass:NSString.class]){
                    NSString *str=(NSString *)val;
                    blankEditor=(str.length==0);
                    editorText=truncateLabel(str,2000);
                }
            }
        }
        id win=attr(root,kAXFocusedWindowAttribute);
        CFRelease(root);
        int max=120;
        BOOL scanTimedOut=NO;
        CFAbsoluteTime deadline=CFAbsoluteTimeGetCurrent()+OD_AX_TIMEOUT_SEC;
        if(!clockOnly&&!scanControls((__bridge AXUIElementRef)win,localMusic?nil:controls,&max,0,area,scale,deadline,&scanTimedOut,&controlsTruncated))
            return fail(scanTimedOut?@"辅助功能扫描超时，已停止采集。":@"检测到敏感输入区域，已停止采集。");
        if(!clockOnly && [target[@"bundle"] isEqual:@"com.apple.finder"] && isAXElement(win)){
            NSDictionary *sortEv=readFinderSortEvidence((__bridge AXUIElementRef)win,deadline);
            sortColumn=sortEv[@"sortColumn"]?:@"";
            sortDirection=sortEv[@"sortDirection"]?:@"";
        }
    }
    if(isSecureInputActive())return fail(@"检测到系统安全输入模式，已停止采集。");
    dispatch_semaphore_t done=dispatch_semaphore_create(0);
    NSMutableDictionary *slot=[NSMutableDictionary dictionary];
    [SCShareableContent getShareableContentExcludingDesktopWindows:YES onScreenWindowsOnly:YES completionHandler:^(SCShareableContent *content,NSError *err){
        SCWindow *chosen=nil;
        for(SCWindow *win in content.windows){
            if(isOwnProcessWindow(win))continue;
            if(win.windowID==[target[@"id"] unsignedIntValue] && win.owningApplication.processID==[target[@"pid"] intValue]){chosen=win;break;}
        }
        if(!chosen||isOwnProcessWindow(chosen)||isSecureInputActive()||!od_live(epoch)){dispatch_semaphore_signal(done);return;}
        SCContentFilter *filter=[[SCContentFilter alloc]initWithDesktopIndependentWindow:chosen];
        SCStreamConfiguration *config=[SCStreamConfiguration new];
        config.width=w; config.height=h; config.showsCursor=NO;
        config.ignoreShadowsSingleWindow=YES;
        [SCScreenshotManager captureImageWithFilter:filter configuration:config completionHandler:^(CGImageRef img,NSError *error){
            NSDictionary *produced=nil;
            if(img && !error && CGImageGetWidth(img)==(size_t)w && CGImageGetHeight(img)==(size_t)h){
                if(clockOnly){
                    // A desktop-independent SCWindow may ignore sourceRect. Crop in
                    // the returned pixel coordinate space before recognizing text.
                    CGFloat band=MIN(84,h);
                    CGImageRef strip=CGImageCreateWithImageInRect(img,CGRectMake(w*.30,h-band,w*.25,band));
                    if(strip){
                        NSBitmapImageRep *rep=[[NSBitmapImageRep alloc]initWithCGImage:strip];
                        CGImageRelease(strip);
                        produced=@{@"footer":rep};
                    }
                }else{
                    NSBitmapImageRep *rep=[[NSBitmapImageRep alloc]initWithCGImage:img];
                    NSData *jpeg=[rep representationUsingType:NSBitmapImageFileTypeJPEG properties:@{NSImageCompressionFactor:localMusic?@0.95:@0.82}];
                    if(jpeg.length)produced=@{
                        @"w":@(w),@"h":@(h),
                        @"image":[jpeg base64EncodedStringWithOptions:0],
                        @"controls":controls,
                        @"blankEditor":@(blankEditor),
                        @"axChecked":@(axChecked),
                        @"controlsTruncated":@(controlsTruncated),
                        @"editorText":editorText?:@"",
                        @"sortColumn":sortColumn?:@"",
                        @"sortDirection":sortDirection?:@""
                    };
                }
            }
            @synchronized(slot){
                if(!slot[@"timedOut"]&&produced)slot[@"answer"]=produced;
            }
            dispatch_semaphore_signal(done);
        }];
    }];
    if(dispatch_semaphore_wait(done,dispatch_time(DISPATCH_TIME_NOW,4*NSEC_PER_SEC))){
        @synchronized(slot){slot[@"timedOut"]=@YES;}
        return fail(@"获取窗口画面超时。");
    }
    NSDictionary *answer=nil;
    @synchronized(slot){answer=slot[@"answer"];}
    if(!front(target))return fail(@"窗口状态变化，未发送截图。");
    return answer?:fail(@"无法读取所选窗口，请检查屏幕录制授权并重选。");
}
static void clearMark(void){
    [marker orderOut:nil]; marker=nil;markedTarget=nil;
    atomic_store_explicit(&markerWinNum,0,memory_order_relaxed);
}
static CGPoint project(NSDictionary *request){
    CGRect box=rect(request[@"target"]);
    return CGPointMake(box.origin.x+[request[@"action"][@"x"] doubleValue]*box.size.width/[request[@"w"] doubleValue],
        box.origin.y+[request[@"action"][@"y"] doubleValue]*box.size.height/[request[@"h"] doubleValue]);
}
static NSDictionary *mark(NSDictionary *r){
    clearMark();
    uint64_t epoch=[r[@"epoch"] unsignedLongLongValue];
    if(!od_live(epoch)||!front(r[@"target"]))return fail(@"目标已变化。");
    CGPoint p=project(r);
    CGFloat y=NSMaxY(NSScreen.screens.firstObject.frame)-p.y;
    if(NSPointInRect(NSMakePoint(p.x,y),composer.frame))return fail(@"浮窗遮住了目标。请拖动浮窗后重试。");
    NSRect frame=NSMakeRect(p.x-38,y-38,76,76);
    marker=[[NSPanel alloc]initWithContentRect:frame styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel backing:NSBackingStoreBuffered defer:NO];
    marker.opaque=NO; marker.backgroundColor=NSColor.clearColor;marker.ignoresMouseEvents=YES;
    marker.level=NSFloatingWindowLevel+2;marker.hidesOnDeactivate=NO;
    marker.sharingType=NSWindowSharingNone;
    marker.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary;
    atomic_store_explicit(&markerWinNum,marker.windowNumber,memory_order_relaxed);
    NSView *v=marker.contentView;v.wantsLayer=YES;
    CAShapeLayer *circle=[CAShapeLayer layer];
    CGPathRef path=CGPathCreateWithEllipseInRect(CGRectMake(15,15,46,46),NULL);
    circle.path=path;CGPathRelease(path);
    circle.strokeColor=[NSColor colorWithSRGBRed:0 green:0.72 blue:1 alpha:1].CGColor;
    circle.fillColor=[NSColor colorWithSRGBRed:0 green:0.66 blue:1 alpha:0.16].CGColor;
    circle.lineWidth=3;circle.shadowOpacity=0.6;circle.shadowRadius=3;
    [v.layer addSublayer:circle];
    CABasicAnimation *pulse=[CABasicAnimation animationWithKeyPath:@"opacity"];
    pulse.fromValue=@0.55;pulse.toValue=@1;pulse.autoreverses=YES;pulse.duration=0.75;pulse.repeatCount=HUGE_VALF;
    if(!NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion)[circle addAnimation:pulse forKey:@"pulse"];
    CAShapeLayer *pointer=[CAShapeLayer layer];
    CGMutablePathRef arrow=CGPathCreateMutable();
    CGPathMoveToPoint(arrow,NULL,38,38);CGPathAddLineToPoint(arrow,NULL,46,10);
    CGPathAddLineToPoint(arrow,NULL,52,21);CGPathAddLineToPoint(arrow,NULL,65,23);CGPathCloseSubpath(arrow);
    pointer.path=arrow;CGPathRelease(arrow);
    pointer.fillColor=[NSColor colorWithSRGBRed:0.05 green:0.24 blue:0.50 alpha:1].CGColor;
    pointer.lineWidth=2;pointer.strokeColor=NSColor.whiteColor.CGColor;pointer.lineJoin=kCALineJoinRound;
    [v.layer addSublayer:pointer];[marker orderFrontRegardless];
    markedEpoch=epoch;markedTarget=r[@"target"];
    return @{};
}
static NSDictionary *applyStep(NSDictionary *r){
    if(isSecureInputActive())return fail(@"检测到系统安全输入模式，已拒绝操作。");
    NSDictionary *a=r[@"action"],*target=r[@"target"];
    NSInteger pid=[target[@"pid"] intValue];
    uint64_t epoch=[r[@"epoch"] unsignedLongLongValue];
    if(!globalListener||!AXIsProcessTrusted()||!front(target)||!od_live(epoch))return fail(@"执行许可或窗口已失效。");
    CGPoint p=project(r);
    AXUIElementRef system=AXUIElementCreateSystemWide(),hit=NULL;
    AXUIElementSetMessagingTimeout(system,0.25);
    AXUIElementCopyElementAtPosition(system,p.x,p.y,&hit);CFRelease(system);
    pid_t actual=0;
    if(!hit)return fail(@"未命中可访问的控件，未操作。");
    __attribute__((objc_precise_lifetime)) id item=CFBridgingRelease(hit);
    if(!isAXElement(item))return fail(@"未命中可访问的控件，未操作。");
    AXUIElementRef hitRef=(__bridge AXUIElementRef)item;
    AXUIElementSetMessagingTimeout(hitRef,0.25);
    AXUIElementGetPid(hitRef,&actual);
    if(actual!=pid||secure(hitRef))return fail(@"目标被遮挡或属于敏感区域。");
    BOOL editor=[target[@"bundle"] isEqual:@"com.apple.TextEdit"];
    BOOL finder=[target[@"bundle"] isEqual:@"com.apple.finder"];
    NSString *kind=a[@"kind"];
    if([kind isEqual:@"type"]&&editor){
        if(![attr(hitRef,kAXRoleAttribute) isEqual:@"AXTextArea"]||![attr(hitRef,kAXValueAttribute) isEqual:@""]||
           ![attr(hitRef,kAXFocusedAttribute) boolValue])return fail(@"仅允许输入到有焦点的 TextEdit 空白文稿。");
        NSString *text=a[@"text"];
        if(!verifyTargetSettled(hitRef,target,epoch,NO,p))return fail(@"写入前目标位置发生漂移，已永久拒绝且未重试。");
        AXError err=AXUIElementSetAttributeValue(hitRef,kAXSelectedTextAttribute,(__bridge CFStringRef)text);
        if(err||![attr(hitRef,kAXValueAttribute) isEqual:text])return fail(@"未能确认输入结果，请手动检查，未重试。");
        return @{@"verified":@YES};
    }
    if([kind isEqual:@"click"]&&finder){
        for(int level=0;level<4&&isAXElement(item);level++){
            AXUIElementRef control=(__bridge AXUIElementRef)item;
            NSString *role=attr(control,kAXRoleAttribute);
            NSString *title=label(control);
            id parent=attr(control,kAXParentAttribute);
            NSString *parentRole=isAXElement(parent)?attr((__bridge AXUIElementRef)parent,kAXRoleAttribute):nil;
            BOOL header=[role isEqual:@"AXButton"]&&([parentRole isEqual:@"AXGroup"]||[parentRole isEqual:@"AXColumn"]||[parentRole isEqual:@"AXTable"]||[parentRole isEqual:@"AXOutline"])&&
             [title rangeOfString:@"^(名称|名字|修改日期|大小|种类|Name|Date Modified|Size|Kind)(，.*|,.*)?$" options:NSRegularExpressionSearch|NSCaseInsensitiveSearch].location!=NSNotFound;
            BOOL view=([role isEqual:@"AXRadioButton"]||[role isEqual:@"AXButton"])&&[title rangeOfString:@"^(列表|图标|分栏|画廊|as list|as icons|as columns|as gallery|list view|icon view|column view|gallery view)(视图|显示)?$" options:NSRegularExpressionSearch|NSCaseInsensitiveSearch].location!=NSNotFound;
            if((header||view)&&CGRectContainsPoint(axBounds(control),p)&&[attr(control,kAXEnabledAttribute) boolValue]){
                if(!verifyTargetSettled(control,target,epoch,YES,p))return fail(@"写入前目标位置发生漂移，已永久拒绝且未重试。");
                AXError err=AXUIElementPerformAction(control,kAXPressAction);
                return err?fail(@"控件未确认操作，已暂停。"):@{};
            }
            item=isAXElement(parent)?parent:nil;
        }
    }
    if([kind isEqual:@"scroll"]&&(finder||editor)){
        for(int level=0;level<10&&isAXElement(item);level++){
            AXUIElementRef node=(__bridge AXUIElementRef)item;
            if([attr(node,kAXRoleAttribute) isEqual:@"AXScrollArea"]){
                id bar=attr(node,kAXVerticalScrollBarAttribute);
                if(!isAXElement(bar))break;
                AXUIElementRef sb=(__bridge AXUIElementRef)bar;
                if(secure(sb))break;
                NSNumber *v=attr(sb,kAXValueAttribute);
                if(![v isKindOfClass:NSNumber.class])break;
                double dest=fmax(0,fmin(1,v.doubleValue-[a[@"lines"] intValue]*0.04));
                if(!verifyTargetSettled(sb,target,epoch,NO,p))return fail(@"写入前目标位置发生漂移，已永久拒绝且未重试。");
                AXError err=AXUIElementSetAttributeValue(sb,kAXValueAttribute,(__bridge CFTypeRef)@(dest));
                return err?fail(@"无法滚动此区域。"):@{};
            }
            id parent=attr(node,kAXParentAttribute);
            item=isAXElement(parent)?parent:nil;
        }
    }
    return fail(@"目标不在可执行控件范围内，未发送输入。");
}
// Buffered audio stays in memory. Rust routes it to the local helper or an approved gateway.
static AVAudioEngine *engine;
static SFSpeechRecognizer *recognizer;
static SFSpeechAudioBufferRecognitionRequest *speech;
static SFSpeechRecognitionTask *speechTask;
static NSMutableData *pcm;
static NSString *transcript=@"", *voiceError=@"";
static int recordingId;
static double level,began,lastSound,noise;
static double lastSnapshotAt=0;
static BOOL buffered,listening,finishing;
static void *gate;
static int clipStart,clipEnd;
static void *(*gateOpen)(const char *);
static void (*gateClose)(void *);
static int (*gateFeed)(void *,const float *,int,int16_t *,int *,int *);
static BOOL openGate(void){
    NSBundle *app=NSBundle.mainBundle;
    NSString *lib=[app.privateFrameworksPath stringByAppendingPathComponent:@"SpeechGate.dylib"];
    if(![NSFileManager.defaultManager fileExistsAtPath:lib])return YES; // Unbundled developer build.
    static dispatch_once_t once;
    dispatch_once(&once,^{
        void *handle=dlopen(lib.fileSystemRepresentation,RTLD_NOW|RTLD_LOCAL);
        if(handle){
            gateOpen=dlsym(handle,"od_gate_open");
            gateClose=dlsym(handle,"od_gate_close");
            gateFeed=dlsym(handle,"od_gate_feed");
        }
    });
    if(!gateOpen||!gateClose||!gateFeed)return NO;
    NSString *model=[app.resourcePath stringByAppendingPathComponent:@"sensevoice/silero_vad.onnx"];
    if(![NSFileManager.defaultManager fileExistsAtPath:model])return NO;
    gate=gateOpen(model.fileSystemRepresentation);
    return gate!=NULL;
}
static void endAudio(void){
    if(gate){gateClose(gate);gate=NULL;}
    if(engine){[engine.inputNode removeTapOnBus:0];[engine stop];engine=nil;}
    [speech endAudio];speech=nil;
    listening=NO;level=0;
}
static void cancelAudio(void){
    recordingId++;endAudio();[speechTask cancel];speechTask=nil;
    clipStart=clipEnd=0;lastSnapshotAt=0;
    finishing=NO;pcm=nil;transcript=@"";voiceError=@"";
}
static void finishAudio(void){
    if(!listening)return;
    if(gate&&lastSound&&pcm.length>44){
        int length=(int)((pcm.length-44)/2);
        int end=clipEnd?MIN(clipEnd,length):length;
        if(clipStart>=0&&clipStart<end){
            pcm.length=44+2*end;
            [pcm replaceBytesInRange:NSMakeRange(44,2*clipStart) withBytes:NULL length:0];
        }
    }
    endAudio();
    if(!buffered){
        finishing=YES;int n=recordingId;
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,2*NSEC_PER_SEC),dispatch_get_main_queue(),^{
            if(n==recordingId&&finishing){voiceError=@"未收到最终识别结果，请重试。";finishing=NO;[speechTask cancel];}
        });
    }
}
static NSDictionary *recordAudio(BOOL capturePCM){
    cancelAudio();
    int session=recordingId;
    if([AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio]!=AVAuthorizationStatusAuthorized){
        [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL ok){}];
        return fail(@"请在系统中允许麦克风，然后再点一次语音。");
    }
    buffered=capturePCM;
    if(!capturePCM){
        if(SFSpeechRecognizer.authorizationStatus!=SFSpeechRecognizerAuthorizationStatusAuthorized){
            [SFSpeechRecognizer requestAuthorization:^(SFSpeechRecognizerAuthorizationStatus s){}];
            return fail(@"请允许语音识别，再次点击开始。");
        }
        recognizer=[[SFSpeechRecognizer alloc]initWithLocale:[NSLocale localeWithLocaleIdentifier:@"zh-CN"]];
        if(!recognizer.supportsOnDeviceRecognition)return fail(@"本机没有中文离线识别支持。可在设置里选网关转写。");
        speech=[SFSpeechAudioBufferRecognitionRequest new];
        speech.requiresOnDeviceRecognition=YES;speech.shouldReportPartialResults=YES;
        speech.contextualStrings=@[@"QQ音乐",@"播放"];
        speechTask=[recognizer recognitionTaskWithRequest:speech resultHandler:^(SFSpeechRecognitionResult *res,NSError *err){
            dispatch_async(dispatch_get_main_queue(),^{
                if(session!=recordingId)return;
                if(res)transcript=res.bestTranscription.formattedString;
                if(err||res.isFinal){endAudio();finishing=NO;
                    if(err)voiceError=@"未能本机转写。请检查语音权限或选择网关。";
                }
            });
        }];
    }else {
        if(!openGate())return fail(@"未能启动本机语音检测，请检查安装包。");
        pcm=[NSMutableData dataWithLength:44];
    }
    engine=[AVAudioEngine new];
    AVAudioInputNode *node=engine.inputNode;
    AVAudioFormat *fmt=[node outputFormatForBus:0];
    if(!fmt.channelCount||fmt.sampleRate<8000){engine=nil;cancelAudio();return fail(@"麦克风不可用。");}
    AVAudioFormat *mono=[[AVAudioFormat alloc]initStandardFormatWithSampleRate:16000 channels:1];
    AVAudioConverter *converter=[[AVAudioConverter alloc]initFromFormat:fmt toFormat:mono];
    if(!converter){engine=nil;cancelAudio();return fail(@"无法转换麦克风采样格式。");}
    converter.downmix=YES;
    began=CACurrentMediaTime();lastSound=0;noise=0.003;listening=YES;
    SFSpeechAudioBufferRecognitionRequest *local=speech;
    [node installTapOnBus:0 bufferSize:2048 format:fmt block:^(AVAudioPCMBuffer *buffer,AVAudioTime *time){
        [local appendAudioPCMBuffer:buffer];
        AVAudioFrameCount capacity=ceil(buffer.frameLength*16000./fmt.sampleRate)+128;
        AVAudioPCMBuffer *output=[[AVAudioPCMBuffer alloc]initWithPCMFormat:mono frameCapacity:capacity];
        __block BOOL supplied=NO;
        AVAudioConverterOutputStatus status=[converter convertToBuffer:output error:nil withInputFromBlock:^AVAudioBuffer *(AVAudioPacketCount n,AVAudioConverterInputStatus *input){
            if(supplied){*input=AVAudioConverterInputStatus_NoDataNow;return nil;}
            supplied=YES;*input=AVAudioConverterInputStatus_HaveData;return buffer;
        }];
        dispatch_async(dispatch_get_main_queue(),^{
            if(session!=recordingId||!listening)return;
            if(status==AVAudioConverterOutputStatus_Error){voiceError=@"麦克风音频转换失败。";endAudio();return;}
            int count=output.frameLength;
            if(!count)return;
            const float *f=output.floatChannelData[0];
            double energy=0;
            for(int i=0;i<count;i++)energy+=f[i]*f[i];
            double rms=sqrt(energy/count);
            level=MIN(1,sqrt(rms)*5);
            double now=CACurrentMediaTime();
            NSMutableData *chunk=capturePCM?[NSMutableData dataWithLength:count*2]:nil;
            int16_t *dst=chunk.mutableBytes;
            BOOL complete=NO;
            if(gate){
                int state=gateFeed(gate,f,count,dst,&clipStart,&clipEnd);
                if(state)lastSound=now;
                complete=state==2;
            }else{
                if(dst)for(int i=0;i<count;i++)dst[i]=(int16_t)(fmin(1,fmax(-1,f[i]))*32767.);
                if(rms>MAX(0.003,noise*2.8))lastSound=now;
                if(!lastSound||rms<noise*1.8)noise=0.9*noise+0.1*rms;
                complete=lastSound>0&&now-began>2&&now-lastSound>1.4;
            }
            if(chunk)[pcm appendData:chunk];
            if(now-began>=18||complete)finishAudio();
        });
    }];
    NSError *err=nil;
    if(![engine startAndReturnError:&err]){cancelAudio();return fail(@"麦克风启动失败。");}
    return @{};
}
static NSDictionary *chooseSpeech(void){
    NSOpenPanel *panel=[NSOpenPanel openPanel];
    panel.allowedContentTypes=@[UTTypeWAV];
    panel.message=@"仅本机转写，选择 18 秒以内的 16 kHz 单声道 WAV。执行模式会直接处理 QQ 音乐点歌。";
    panel.level=MAX(panel.level,composer.level+1);
    if([panel runModal]!=NSModalResponseOK)return @{@"cancelled":@YES};
    AVAudioFile *file=[[AVAudioFile alloc] initForReading:panel.URL commonFormat:AVAudioPCMFormatInt16 interleaved:NO error:nil];
    AVAudioFormat *fmt=file.processingFormat;
    if(!file||fmt.sampleRate!=16000||fmt.channelCount!=1||file.length<=0||file.length>18*16000)
        return fail(@"请选择 18 秒以内的 16 kHz 单声道 WAV。");
    AVAudioPCMBuffer *buf=[[AVAudioPCMBuffer alloc]initWithPCMFormat:fmt frameCapacity:(AVAudioFrameCount)file.length];
    if(![file readIntoBuffer:buf error:nil]||!buf.int16ChannelData||!buf.frameLength)return fail(@"无法读取语音。");
    cancelAudio();
    pcm=[NSMutableData dataWithLength:44];
    [pcm appendBytes:buf.int16ChannelData[0] length:buf.frameLength*2];
    lastSound=1;
    return @{};
}
static double recentPcmEnergy(NSData *data){
    if(!data||data.length<=44)return 0.0;
    NSUInteger totalSamples=(data.length-44)/sizeof(int16_t);
    if(!totalSamples)return 0.0;
    const NSUInteger windowSamples=2560; // 160ms @ 16kHz
    NSUInteger count=MIN(totalSamples,windowSamples);
    NSUInteger startSample=totalSamples-count;
    const int16_t *samples=(const int16_t *)((const uint8_t *)data.bytes+44);
    double sumSq=0.0;
    for(NSUInteger i=0;i<count;i++){
        double v=samples[startSample+i]/32768.0;
        sumSq+=v*v;
    }
    return sqrt(sumSq/(double)count);
}
static NSDictionary *speechSnapshot(void){
    double energy=recentPcmEnergy(pcm);
    BOOL resumed=energy>0.018;
    if(!listening||!buffered||!pcm||pcm.length<=44){
        return @{@"active":@(listening),@"recentEnergy":@(energy),@"speechResumed":@(resumed),@"sampleCount":@(0)};
    }
    double now=CACurrentMediaTime();
    if(lastSnapshotAt>0&&(now-lastSnapshotAt)<0.25){
        return @{@"throttled":@YES,@"recentEnergy":@(energy),@"speechResumed":@(resumed)};
    }
    lastSnapshotAt=now;
    NSMutableData *copy=[pcm mutableCopy];
    uint32_t n=(uint32_t)(copy.length-44);
    uint32_t header[]={0x46464952,n+36,0x45564157,0x20746d66,16,65537,16000,32000,1048578,0x61746164,n};
    memcpy(copy.mutableBytes,header,44);
    NSString *wav=[copy base64EncodedStringWithOptions:0];
    NSUInteger sampleCount=n/sizeof(int16_t);
    return @{@"wav":wav?:@"",@"recentEnergy":@(energy),@"speechResumed":@(resumed),@"sampleCount":@(sampleCount)};
}
static NSDictionary *audioStatus(void){
    if(voiceError.length)return fail(voiceError);
    if(!listening&&!finishing&&pcm.length>44){
        if(!lastSound){cancelAudio();return fail(@"未检测到语音。");}
        uint32_t n=(uint32_t)pcm.length-44;
        uint32_t header[]={0x46464952,n+36,0x45564157,0x20746d66,16,65537,16000,32000,1048578,0x61746164,n};
        memcpy(pcm.mutableBytes,header,44);
        NSString *data=[pcm base64EncodedStringWithOptions:0];pcm=nil;
        return @{@"wav":data};
    }
    return @{@"active":@((BOOL)(listening||finishing)),@"heard":@((BOOL)(lastSound>0)),@"finishing":@(finishing),@"text":transcript,@"level":@(level)};
}
static OSStatus hotKeyHandler(EventHandlerCallRef h,EventRef e,void *user){
    od_event(3);return noErr;
}
static BOOL registerKey(BOOL alt){
    if(shortcut){UnregisterEventHotKey(shortcut);shortcut=NULL;}
    EventHotKeyID key={'ODiv',1};
    OSStatus result=RegisterEventHotKey(kVK_Space,controlKey|(alt?optionKey:shiftKey),key,GetApplicationEventTarget(),0,&shortcut);
    if(!result)[NSUserDefaults.standardUserDefaults setBool:alt forKey:@"useOption"];
    return result==noErr;
}
static _Atomic double lastKeyInput;
#include "Music.inc"
#include "Browser.inc"
static _Atomic double lastDesktopInput;
static void watchEvent(NSEvent *event,BOOL local){
    if(event.CGEvent && CGEventGetIntegerValueField(event.CGEvent,kCGEventSourceUserData)==odInputTag)return;
    if(event.type==NSEventTypeKeyDown&&event.keyCode==kVK_Escape&&!event.isARepeat){
        if(lastEscape>0&&event.timestamp-lastEscape<=1){od_event(2);lastEscape=0;clearMark();cancelAudio();return;}
        lastEscape=event.timestamp;
    }
    if(!local){
        // Activation can generate a stationary mouse event with no physical movement.
        if(event.type==NSEventTypeMouseMoved&&event.deltaX==0&&event.deltaY==0)return;
        double now=NSProcessInfo.processInfo.systemUptime;
        atomic_store_explicit(&lastDesktopInput,now,memory_order_relaxed);
        if(event.type==NSEventTypeKeyDown)atomic_store_explicit(&lastKeyInput,now,memory_order_relaxed);
        if(event.type!=NSEventTypeMouseMoved)clearMark();
        if(event.type==NSEventTypeMouseMoved){
            extern void od_motion(double,double);
            od_motion(event.deltaX,event.deltaY);
        }else{
            od_event(event.type==NSEventTypeKeyDown?4:event.type==NSEventTypeScrollWheel?5:6);
        }
    }
}
static void setupMonitor(void){
    if(!globalListener&&AXIsProcessTrusted()){
        globalListener=[NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskMouseMoved|NSEventMaskLeftMouseDown|NSEventMaskRightMouseDown|NSEventMaskKeyDown|NSEventMaskScrollWheel|NSEventMaskLeftMouseDragged handler:^(NSEvent *e){watchEvent(e,NO);}];
    }
}
@interface ODMenu:NSObject
- (void)toggle:(id)sender;
- (void)openFull:(id)sender;
- (void)openSettings:(id)sender;
- (void)halt:(id)sender;
@end
@implementation ODMenu
-(void)toggle:(id)sender{od_event(3);}
-(void)openFull:(id)sender{od_event(7);}
-(void)openSettings:(id)sender{od_event(8);}
-(void)halt:(id)sender{od_event(2);cancelAudio();clearMark();}
@end
static ODMenu *delegate;
static void installStatusMenu(NSString *locale){
    NSArray<NSString *> *titles;
    if([locale hasPrefix:@"en"]){
        titles=@[@"Show or Hide KiteDive", @"Open Full View", @"Settings…", @"Stop Current Task", @"Quit KiteDive"];
    }else if([locale hasPrefix:@"ja"]){
        titles=@[@"KiteDive を表示／非表示", @"メイン画面を開く", @"設定…", @"現在のタスクを停止", @"KiteDive を終了"];
    }else{
        titles=@[@"显示或收起 KiteDive", @"打开完整界面", @"设置…", @"停止当前任务", @"退出 KiteDive"];
    }
    NSMenu *menu=[NSMenu new];
    [menu addItemWithTitle:titles[0] action:@selector(toggle:) keyEquivalent:@""].target=delegate;
    [menu addItemWithTitle:titles[1] action:@selector(openFull:) keyEquivalent:@""].target=delegate;
    [menu addItemWithTitle:titles[2] action:@selector(openSettings:) keyEquivalent:@","].target=delegate;
    [menu addItem:[NSMenuItem separatorItem]];
    [menu addItemWithTitle:titles[3] action:@selector(halt:) keyEquivalent:@""].target=delegate;
    [menu addItem:[NSMenuItem separatorItem]];
    [menu addItemWithTitle:titles[4] action:@selector(terminate:) keyEquivalent:@"q"].target=NSApp;
    statusItem.menu=menu;
}
void od_init(void *window){
    composer=(__bridge NSWindow *)window;
    composer.level=NSFloatingWindowLevel;
    // Keep composer visible to user screenshots; KiteDive's own captureRegion()
    // strictly excludes own-PID windows via isOwnProcessWindow() and single-window SCContentFilter.
    atomic_store_explicit(&composerWinNum,composer.windowNumber,memory_order_relaxed);
    composer.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary;
    composer.contentView.wantsLayer=YES;
    composer.contentView.layer.cornerRadius=21;
    composer.contentView.layer.masksToBounds=YES;
    composer.opaque=NO;composer.backgroundColor=NSColor.clearColor;
    NSScreen *screen=NSScreen.mainScreen;
    [composer setFrameTopLeftPoint:NSMakePoint(NSMidX(screen.visibleFrame)-composer.frame.size.width/2,NSMaxY(screen.visibleFrame)-22)];
    EventTypeSpec spec={kEventClassKeyboard,kEventHotKeyPressed};
    InstallApplicationEventHandler(hotKeyHandler,1,&spec,NULL,NULL);
    BOOL alt=[NSUserDefaults.standardUserDefaults objectForKey:@"useOption"]?[NSUserDefaults.standardUserDefaults boolForKey:@"useOption"]:YES;
    if(!registerKey(alt))registerKey(!alt);
    localListener=[NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskKeyDown handler:^NSEvent *(NSEvent *e){watchEvent(e,YES);return e;}];
    setupMonitor();
    statusItem=[NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
    NSImage *badge=[NSApp.applicationIconImage copy];
    badge.size=NSMakeSize(20,20);
    statusItem.button.image=badge;
    statusItem.button.accessibilityLabel=@"KiteDive";
    delegate=[ODMenu new];
    installStatusMenu(NSLocale.preferredLanguages.firstObject);
    [NSTimer scheduledTimerWithTimeInterval:0.3 repeats:YES block:^(NSTimer *timer){
        if(marker&&(!od_live(markedEpoch)||!front(markedTarget)))clearMark();
    }];
    [NSWorkspace.sharedWorkspace.notificationCenter addObserverForName:NSWorkspaceSessionDidResignActiveNotification object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){[delegate halt:nil];}];
    [NSWorkspace.sharedWorkspace.notificationCenter addObserverForName:NSWorkspaceWillSleepNotification object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){[delegate halt:nil];}];
}
// Resolve exact names under the standard app directories. Never open an arbitrary URL.
static NSString *normalized(NSString *s){
    return [[[s precomposedStringWithCompatibilityMapping] lowercaseString] stringByReplacingOccurrencesOfString:@" " withString:@""];
}
static NSDictionary *launchInstalled(NSString *name,uint64_t epoch){
    NSString *wanted=normalized(name);
    NSDictionary *aliases=@{@"qq音乐":@"com.tencent.QQMusicMac",@"qqmusic":@"com.tencent.QQMusicMac",
        @"文本编辑":@"com.apple.TextEdit",@"访达":@"com.apple.finder",@"finder":@"com.apple.finder",
        @"计算器":@"com.apple.calculator",@"备忘录":@"com.apple.Notes"};
    NSString *identity=aliases[wanted];
    NSMutableArray<NSURL *> *matches=[NSMutableArray array];
    NSFileManager *fm=NSFileManager.defaultManager;
    if(identity){
        NSURL *known=[NSWorkspace.sharedWorkspace URLForApplicationWithBundleIdentifier:identity];
        if(known)[matches addObject:known];
    }else{
        for(NSString *dir in @[@"/Applications",@"/System/Applications",@"/System/Applications/Utilities", [NSHomeDirectory() stringByAppendingPathComponent:@"Applications"]]){
            NSArray *apps=[fm contentsOfDirectoryAtURL:[NSURL fileURLWithPath:dir] includingPropertiesForKeys:nil options:NSDirectoryEnumerationSkipsHiddenFiles error:nil];
            for(NSURL *app in apps){
                if(![app.pathExtension.lowercaseString isEqual:@"app"]||![app.path isEqual:app.URLByResolvingSymlinksInPath.path])continue;
                NSString *base=app.lastPathComponent.stringByDeletingPathExtension;
                NSString *title=[fm displayNameAtPath:app.path];
                if([title.pathExtension.lowercaseString isEqual:@"app"])title=title.stringByDeletingPathExtension;
                if([normalized(base) isEqual:wanted]||[normalized(title) isEqual:wanted])[matches addObject:app];
            }
        }
    }
    if(matches.count!=1)return fail(matches.count?@"有多个同名应用，请改用完整应用名称。":@"未找到完全匹配的已安装应用，请检查名称。");
    NSURL *url=matches.firstObject.URLByResolvingSymlinksInPath;
    NSBundle *bundle=[NSBundle bundleWithURL:url];
    NSString *bid=bundle.bundleIdentifier;
    if(!bid.length || [bid isEqual:NSBundle.mainBundle.bundleIdentifier] || (identity&&![bid isEqual:identity]) ||
       (![url.path hasPrefix:@"/Applications/"] && ![url.path hasPrefix:@"/System/"] && ![url.path hasPrefix:[NSHomeDirectory() stringByAppendingString:@"/Applications/"]]))
        return fail(@"不支持打开此应用位置。");
    if(!od_live(epoch))return fail(@"已取消。");
    NSWorkspaceOpenConfiguration *cfg=[NSWorkspaceOpenConfiguration configuration];
    cfg.activates=YES;cfg.createsNewApplicationInstance=NO;
    [NSWorkspace.sharedWorkspace openApplicationAtURL:url configuration:cfg completionHandler:nil];
    return @{@"bundle":bid,@"name":name};
}
static NSDictionary *launchStatus(NSString *bid){
    NSRunningApplication *app=NSWorkspace.sharedWorkspace.frontmostApplication;
    BOOL active=[app.bundleIdentifier isEqual:bid];
    BOOL visible=NO;
    if(active){
        NSArray *items=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly|kCGWindowListExcludeDesktopElements,kCGNullWindowID));
        for(NSDictionary *item in items){
            if([item[@"kCGWindowOwnerPID"] intValue]==app.processIdentifier && [item[@"kCGWindowLayer"] intValue]==0 && [item[@"kCGWindowBounds"][@"Width"] intValue]>120 && [item[@"kCGWindowBounds"][@"Height"] intValue]>70){visible=YES;break;}
        }
    }
    return @{@"front":@(active),@"visible":@(visible)};
}
// Resolve a standard unmodified Command shortcut in the target's own menus.
static id menuCommand(AXUIElementRef node,NSString *key,int depth){
    if(!node||depth>3)return nil;
    NSString *cmd=attr(node,kAXMenuItemCmdCharAttribute);
    if([cmd.uppercaseString isEqual:key]&&[attr(node,kAXEnabledAttribute) boolValue]&&
       [attr(node,kAXMenuItemCmdModifiersAttribute) integerValue]==0)return (__bridge id)node;
    for(id child in attr(node,kAXChildrenAttribute)){
        id found=menuCommand((__bridge AXUIElementRef)child,key,depth+1);
        if(found)return found;
    }
    return nil;
}

// Locate an enabled "New Document" / "新建文稿" button inside a TextEdit cold-start open panel.
static id openPanelNewButton(AXUIElementRef node,int depth,int *budget,CFAbsoluteTime deadline){
    if(!node||depth>8||--*budget<0||CFAbsoluteTimeGetCurrent()>=deadline)return nil;
    NSString *role=attr(node,kAXRoleAttribute);
    if([role isEqual:@"AXButton"]&&[attr(node,kAXEnabledAttribute) boolValue]){
        NSString *title=label(node);
        if([title isEqual:@"New Document"]||[title isEqual:@"新建文稿"])return (__bridge id)node;
    }
    for(id child in attr(node,kAXChildrenAttribute)){
        if(CFAbsoluteTimeGetCurrent()>=deadline)return nil;
        id found=openPanelNewButton((__bridge AXUIElementRef)child,depth+1,budget,deadline);
        if(found)return found;
    }
    return nil;
}

static id findOpenPanelNewButton(NSArray *windows){
    CFAbsoluteTime deadline=CFAbsoluteTimeGetCurrent()+OD_AX_TIMEOUT_SEC;
    for(id win in windows){
        if(CFAbsoluteTimeGetCurrent()>=deadline)break;
        AXUIElementRef w=(__bridge AXUIElementRef)win;
        NSString *sub=attr(w,kAXSubroleAttribute);
        BOOL modal=[attr(w,kAXModalAttribute) boolValue]||
            [sub isEqual:@"AXDialog"]||[sub isEqual:@"AXSystemDialog"]||
            [attr(w,kAXRoleAttribute) isEqual:@"AXSheet"];
        if(!modal)continue;
        int budget=160;
        id btn=openPanelNewButton(w,0,&budget,deadline);
        if(btn)return btn;
    }
    return nil;
}

static NSDictionary *draftAction(NSDictionary *r){
    static NSArray *prior;
    static uint64_t bound;
    static pid_t pid;
    if(isSecureInputActive())return fail(@"检测到系统安全输入模式，已拒绝操作。");
    NSRunningApplication *app=NSWorkspace.sharedWorkspace.frontmostApplication;
    uint64_t epoch=[r[@"epoch"] unsignedLongLongValue];
    if(!globalListener||!AXIsProcessTrusted()||![app.bundleIdentifier isEqual:@"com.apple.TextEdit"]||
       ![app.bundleURL.path hasPrefix:@"/System/Applications/"]||!od_live(epoch))
        return fail(@"文本编辑不在前台或控制已中止。");
    AXUIElementRef root=AXUIElementCreateApplication(app.processIdentifier);
    AXUIElementSetMessagingTimeout(root,OD_AX_TIMEOUT_SEC);
    __attribute__((objc_precise_lifetime)) id owner=CFBridgingRelease(root);
    if([r[@"op"] isEqual:@"newDraft"]){
        NSArray *windows=attr(root,kAXWindowsAttribute);
        if(!app.active||!od_live(epoch)||bound==epoch)
            return fail(@"无法确认新建文稿命令。");
        if(!windows)return @{@"pending":@YES};
        // Cold-start TextEdit often presents a modal Open Panel where Cmd+N is disabled.
        // Prefer its explicit "New Document" / "新建文稿" button if present, strictly one-shot.
        id panelBtn=findOpenPanelNewButton(windows);
        id item=panelBtn?:menuCommand((__bridge AXUIElementRef)attr(root,kAXMenuBarAttribute),@"N",0);
        // App activation can precede the open panel and menu initialization.
        // This is the only retryable result, strictly before dispatch.
        if(!item)return @{@"pending":@YES};
        prior=[windows copy];pid=app.processIdentifier;bound=epoch;
        if(AXUIElementPerformAction((__bridge AXUIElementRef)item,kAXPressAction))
            return fail(@"无法新建文稿。");
        return @{@"via":panelBtn?@"openPanel":@"menu"};
    }
    if(bound!=epoch||!prior||pid!=app.processIdentifier)return fail(@"文稿会话已变化。");
    id window=attr(root,kAXFocusedWindowAttribute);
    id focus=attr(root,kAXFocusedUIElementAttribute);
    AXUIElementRef field=(__bridge AXUIElementRef)focus;
    if(!window||[prior containsObject:window]||![attr(field,kAXRoleAttribute) isEqual:@"AXTextArea"])
        return @{@"pending":@YES};
    prior=nil; // Consume before mutation, including ambiguous write failures.
    AXUIElementRef win=(__bridge AXUIElementRef)window;
    if(![attr(win,kAXSubroleAttribute) isEqual:@"AXStandardWindow"]||attr(win,kAXDocumentAttribute)||
       ![attr(field,kAXWindowAttribute) isEqual:window]||secure(field)||![attr(field,kAXValueAttribute) isEqual:@""]||
       ![attr(field,kAXFocusedAttribute) boolValue]||!app.active||!od_live(epoch))
        return fail(@"无法确认新建的空白文稿，未写入。");
    NSString *text=r[@"text"];
    if(AXUIElementSetAttributeValue(field,kAXSelectedTextAttribute,(__bridge CFStringRef)text)||
       ![attr(field,kAXValueAttribute) isEqual:text])return fail(@"未能回读核对文稿，未重试。");
    NSString *docTitle=label(win);
    return @{@"verified":@YES,@"docTitle":docTitle?:@""};
}

static NSDictionary *releaseKeys(NSArray *keys){
    if(!AXIsProcessTrusted()||![keys isKindOfClass:NSArray.class]||!keys.count)
        return @{@"released":@(0)};
    NSUInteger count=0;
    for(id item in keys){
        if(![item isKindOfClass:NSString.class])continue;
        NSString *name=(NSString *)item;
        CGKeyCode keyCode=0;
        BOOL isKey=NO;
        if([name isEqualToString:@"command"]){keyCode=(CGKeyCode)kVK_Command;isKey=YES;}
        else if([name isEqualToString:@"shift"]){keyCode=(CGKeyCode)kVK_Shift;isKey=YES;}
        else if([name isEqualToString:@"option"]){keyCode=(CGKeyCode)kVK_Option;isKey=YES;}
        else if([name isEqualToString:@"control"]){keyCode=(CGKeyCode)kVK_Control;isKey=YES;}
        if(isKey){
            CGEventRef ev=CGEventCreateKeyboardEvent(NULL,keyCode,false);
            if(ev){
                CGEventSetIntegerValueField(ev,kCGEventSourceUserData,odInputTag);
                CGEventPost(kCGHIDEventTap,ev);
                CFRelease(ev);
                count++;
            }
            continue;
        }
        BOOL left=[name isEqualToString:@"mouse_left"];
        BOOL right=!left&&[name isEqualToString:@"mouse_right"];
        if(left||right){
            CGPoint loc=CGPointZero;
            CGEventRef probe=CGEventCreate(NULL);
            if(probe){
                loc=CGEventGetLocation(probe);
                CFRelease(probe);
            }
            CGEventRef ev=CGEventCreateMouseEvent(
                NULL,
                left?kCGEventLeftMouseUp:kCGEventRightMouseUp,
                loc,
                left?kCGMouseButtonLeft:kCGMouseButtonRight
            );
            if(ev){
                CGEventSetIntegerValueField(ev,kCGEventSourceUserData,odInputTag);
                CGEventPost(kCGHIDEventTap,ev);
                CFRelease(ev);
                count++;
            }
        }
    }
    return @{@"released":@(count)};
}

static NSDictionary *bridge(NSDictionary *r){
    NSString *op=r[@"op"];
    if([op isEqual:@"releaseKeys"])return releaseKeys(r[@"keys"]);
    if([op isEqual:@"webRead"])return webRead(r);
    if([op isEqual:@"musicLocate"]||[op isEqual:@"musicClock"])return musicFrame(r);
    if([op isEqual:@"recognizeFrame"])return [r[@"clock"] boolValue]?musicClock(r):musicLocate(r);
    if([op isEqual:@"capture"])return captureRegion(r[@"target"],[r[@"epoch"] unsignedLongLongValue],NO,NO);
    if([op isEqual:@"key"])return readKey(r[@"base"]);
    if([op isEqual:@"hasKey"])return hasKey(r[@"base"]);
    if([op isEqual:@"clearKey"])return clearKey(r[@"base"]);
    if([op isEqual:@"find"])return findWindow(r[@"token"])?:fail(@"找不到此窗口，请重新选择。");
    return mainCall(^NSDictionary *{
        if([op isEqual:@"clear"] && r[@"epoch"] && markedEpoch!=[r[@"epoch"] unsignedLongLongValue])return @{};
        if(![op isEqual:@"clear"] && r[@"epoch"] && !od_live([r[@"epoch"] unsignedLongLongValue]))return fail(@"已取消。");
        if(parkedEpoch&&!od_live(parkedEpoch))restoreMusicBar(parkedEpoch);
        if([op isEqual:@"newDraft"]||[op isEqual:@"fillDraft"])return draftAction(r);
        if([op isEqual:@"desktopIdle"])
            return @{@"idle":webFlag(NSProcessInfo.processInfo.systemUptime-atomic_load_explicit(&lastDesktopInput,memory_order_relaxed)>=0.85)};
        if([op isEqual:@"resumePage"]){
            if(isSecureInputActive())return fail(@"检测到系统安全输入模式，已停止读取。");
            NSRunningApplication *browser=[NSRunningApplication runningApplicationsWithBundleIdentifier:r[@"browser"]].firstObject;
            uint64_t epoch=[r[@"epoch"] unsignedLongLongValue];
            id doc=webDocument(browser);
            if(browser&&!webEditing(browser)&&(!doc||!webAddress((__bridge AXUIElementRef)doc).length))
                return @{@"transient":@YES,@"reason":@"focus_drift"};
            if(browser&&webEditing(browser))
                return @{@"same":@NO,@"reason":@"editing"};
            NSString *actual=doc?webAddress((__bridge AXUIElementRef)doc):@"";
            if(!doc||![actual isEqual:r[@"expected"]])
                return @{@"same":@NO,@"reason":doc?@"url_changed":@"focus_drift"};
            if(!webBindResumed(epoch,doc,[r[@"processRestart"] boolValue],[r[@"pendingNavigation"] boolValue]))
                return @{@"same":@NO,@"reason":@"focus_drift"};
            return @{@"same":@YES};
        }
        if([op isEqual:@"webOpen"]){
            setupMonitor();
            if(!AXIsProcessTrusted()||!globalListener)return fail(@"请允许 KiteDive 使用设备控制和数据访问。");
            return webOpen(r);
        }
        if([op hasPrefix:@"music"]){
            setupMonitor();
            NSDictionary *result=dispatchMusic(r);
            if([op isEqual:@"musicConfirmClick"]||result[@"error"])
                restoreMusicBar([r[@"epoch"] unsignedLongLongValue]);
            return result;
        }
        if([op isEqual:@"launch"])return launchInstalled(r[@"name"],[r[@"epoch"] unsignedLongLongValue]);
        if([op isEqual:@"launched"])return launchStatus(r[@"bundle"]);
        if([op isEqual:@"info"]){
            setupMonitor();
            return @{@"screen":@(CGPreflightScreenCaptureAccess()),@"ax":@(AXIsProcessTrusted()&&globalListener!=nil),@"mic":@([AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio]==AVAuthorizationStatusAuthorized),@"shortcut":shortcut?([NSUserDefaults.standardUserDefaults boolForKey:@"useOption"]?@"⌃⌥Space":@"⌃⇧Space"):@"未注册",@"secureInput":@(isSecureInputActive()),@"hideFromCapture":@(composer && composer.sharingType==NSWindowSharingNone)};
        }
        if([op isEqual:@"menuLocale"]){
            installStatusMenu(r[@"locale"]);
            return @{};
        }
        if([op isEqual:@"privacyCapture"]){
            if(composer)composer.sharingType=[r[@"hide"] boolValue]?NSWindowSharingNone:NSWindowSharingReadOnly;
            return @{@"hidden":@(composer && composer.sharingType==NSWindowSharingNone)};
        }
        if([op isEqual:@"list"])return @{@"windows":windows()};
        if([op isEqual:@"raise"]){
            NSDictionary *d=r[@"target"];
            NSRunningApplication *app=[NSRunningApplication runningApplicationWithProcessIdentifier:[d[@"pid"] intValue]];
            if(![findWindow(d[@"token"])[@"bounds"] isEqual:d[@"bounds"]])return fail(@"窗口已变化，请重选。");
            if(AXIsProcessTrusted()){
                AXUIElementRef root=AXUIElementCreateApplication(app.processIdentifier);
                AXUIElementSetMessagingTimeout(root,OD_AX_TIMEOUT_SEC);
                NSArray *wins=attr(root,kAXWindowsAttribute);
                for(id obj in wins){
                    AXUIElementRef win=(__bridge AXUIElementRef)obj;
                    if(CGRectEqualToRect(axBounds(win),rect(d))){AXUIElementPerformAction(win,kAXRaiseAction);break;}
                }
                CFRelease(root);
            }
            [app activateWithOptions:0];return @{};
        }
        if([op isEqual:@"caption"]){
            if(![r[@"working"] boolValue])restoreMusicBar(parkedEpoch);
            showCaption(r[@"note"],[r[@"working"] boolValue]);return @{};
        }
        if([op isEqual:@"layout"]){
            NSRect f=composer.frame;
            CGFloat height=MAX(38,MIN(620,[r[@"height"] doubleValue]));
            CGFloat width=MAX(96,MIN(432,[r[@"width"] doubleValue]));
            f.origin.x=round(NSMidX(f)-width/2);f.size.width=width;
            composer.contentView.layer.cornerRadius=[r[@"working"] boolValue]?0:(height<=40?height/2:20);
            f.origin.y+=f.size.height-height;f.size.height=height;
            NSRect bounds=composer.screen.visibleFrame;
            f.origin.x=MAX(NSMinX(bounds)+8,MIN(f.origin.x,NSMaxX(bounds)-width-8));
            f.origin.y=MAX(bounds.origin.y,MIN(f.origin.y,NSMaxY(bounds)-height));
            if([r[@"anchor"] isKindOfClass:NSNumber.class]){
                int pos=[r[@"anchor"] intValue];
                f.origin.x=pos==0?NSMidX(bounds)-f.size.width/2:pos<0?bounds.origin.x+18:NSMaxX(bounds)-f.size.width-18;
                f.origin.y=NSMaxY(bounds)-20;
            }
            [composer setFrame:f display:YES];[composer invalidateShadow];return @{};
        }
        if([op isEqual:@"access"]){
            if([r[@"kind"] isEqual:@"screen"])CGRequestScreenCaptureAccess();
            else AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)@{(__bridge NSString *)kAXTrustedCheckOptionPrompt:@YES});
            return @{};
        }
        if([op isEqual:@"shortcut"]){
            BOOL alt=[NSUserDefaults.standardUserDefaults boolForKey:@"useOption"];
            if(!registerKey(!alt)){registerKey(alt);return fail(@"该快捷键被占用。");}return @{};
        }
        if([op isEqual:@"prompt"])return promptKey(r[@"base"]);
        if([op isEqual:@"mark"])return mark(r);
        if([op isEqual:@"act"])return applyStep(r);
        if([op isEqual:@"clear"]){clearMark();return @{};}
        if([op isEqual:@"record"])return recordAudio([r[@"buffered"] boolValue]);
        if([op isEqual:@"chooseSpeech"])return chooseSpeech();
        if([op isEqual:@"speech"])return audioStatus();
        if([op isEqual:@"speechSnapshot"])return speechSnapshot();
        if([op isEqual:@"finish"]){finishAudio();return @{};}
        if([op isEqual:@"cancel"]){cancelAudio();clearMark();return @{};}
        return fail(@"未知系统操作。");
    });
}
char *od_call(const char *raw){
    @autoreleasepool {
        @try{
            NSDictionary *arg=[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:raw length:strlen(raw)] options:0 error:nil];
            NSData *data=[NSJSONSerialization dataWithJSONObject:bridge(arg) options:0 error:nil];
            NSString *json=[[NSString alloc]initWithData:data encoding:NSUTF8StringEncoding];
            if(json)return strdup(json.UTF8String);
        }@catch(NSException *exception){}
        return strdup("{\"error\":\"macOS 接口调用失败\"}");
    }
}
void od_free(char *ptr){free(ptr);}
