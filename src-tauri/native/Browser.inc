// Read one active top-level web area. No screenshots, keyboard events,
// JavaScript execution, form values, or profile/history access.
#include "WebDocument.inc"
static NSString *webAddress(AXUIElementRef e){
    id u=attr(e,kAXURLAttribute);
    if([u isKindOfClass:NSURL.class])return [u absoluteString];
    return [u isKindOfClass:NSString.class]?u:@"";
}
static id webArea(AXUIElementRef e,int depth,int *budget,CFAbsoluteTime deadline,BOOL *timedOut){
    if(!e||depth>18||--*budget<0)return nil;
    if(CFAbsoluteTimeGetCurrent()>=deadline){
        if(timedOut)*timedOut=YES;
        return nil;
    }
    NSString *role=attr(e,kAXRoleAttribute);
    if([role isEqual:@"AXWebArea"])return (__bridge id)e;
    if([@[@"AXToolbar",@"AXTabGroup",@"AXMenuBar",@"AXButton",@"AXTextField"] containsObject:role])return nil;
    for(id child in [attr(e,kAXChildrenAttribute) reverseObjectEnumerator]){
        if(CFAbsoluteTimeGetCurrent()>=deadline){
            if(timedOut)*timedOut=YES;
            return nil;
        }
        id found=webArea((__bridge AXUIElementRef)child,depth+1,budget,deadline,timedOut);
        if(found)return found;
        if(timedOut&&*timedOut)return nil;
    }
    return nil;
}
static id webDocument(NSRunningApplication *app){
    if(!app||isSecureInputActive())return nil;
    AXUIElementRef root=AXUIElementCreateApplication(app.processIdentifier);
    AXUIElementSetMessagingTimeout(root,OD_AX_TIMEOUT_SEC);
    AXUIElementSetAttributeValue(root,CFSTR("AXManualAccessibility"),kCFBooleanTrue);
    id window=attr(root,kAXFocusedWindowAttribute)?:attr(root,kAXMainWindowAttribute);
    CFRelease(root);
    int budget=250;
    BOOL timedOut=NO;
    id area=webArea((__bridge AXUIElementRef)window,0,&budget,CFAbsoluteTimeGetCurrent()+OD_AX_TIMEOUT_SEC,&timedOut);
    return timedOut?nil:area;
}
static NSString *webBundle(NSDictionary *r){
    NSString *bundle=r[@"browser"];
    if([bundle isEqual:@"default"])
        return [NSBundle bundleWithURL:[NSWorkspace.sharedWorkspace URLForApplicationToOpenURL:
            [NSURL URLWithString:@"https://example.org/"]]].bundleIdentifier;
    return bundle;
}
static BOOL webEditing(NSRunningApplication *app){
    if(!app)return NO;
    if(isSecureInputActive())return YES;
    AXUIElementRef root=AXUIElementCreateApplication(app.processIdentifier);
    AXUIElementSetMessagingTimeout(root,OD_AX_TIMEOUT_SEC);
    id focus=attr(root,kAXFocusedUIElementAttribute);
    CFRelease(root);
    if(!focus)return NO;
    AXUIElementRef f=(__bridge AXUIElementRef)focus;
    if(secure(f))return YES;
    NSString *role=attr(f,kAXRoleAttribute);
    return [role containsString:@"TextField"]||[role isEqual:@"AXTextArea"]||[role isEqual:@"AXComboBox"];
}
// Never descend into page contents while looking for a tab.
static void webTabs(AXUIElementRef e,int depth,int *budget,NSMutableArray *tabs,CFAbsoluteTime deadline,BOOL *timedOut){
    if(!e||depth>14||--*budget<0||tabs.count>=100)return;
    if(CFAbsoluteTimeGetCurrent()>=deadline){
        if(timedOut)*timedOut=YES;
        return;
    }
    NSString *role=attr(e,kAXRoleAttribute);
    if(!role||[role isEqual:@"AXWebArea"]||[role isEqual:@"AXButton"]||
       [role isEqual:@"AXTextField"]||[role isEqual:@"AXMenuBar"])return;
    if([role isEqual:@"AXTab"]||([role isEqual:@"AXRadioButton"]&&[attr(e,kAXSubroleAttribute) isEqual:@"AXTabButton"])){
        [tabs addObject:(__bridge id)e];return;
    }
    if([role isEqual:@"AXTabGroup"]){
        NSArray *items=attr(e,kAXTabsAttribute);
        if(items.count){
            for(id item in items)if(tabs.count<100)[tabs addObject:item];
            return;
        }
    }
    for(id child in attr(e,kAXChildrenAttribute)){
        if(*budget<=0||tabs.count>=100)break;
        if(CFAbsoluteTimeGetCurrent()>=deadline){
            if(timedOut)*timedOut=YES;
            break;
        }
        webTabs((__bridge AXUIElementRef)child,depth+1,budget,tabs,deadline,timedOut);
        if(timedOut&&*timedOut)break;
    }
}
// Main-thread only. Some browsers don't expose URLs on tab buttons. Cache
// only previously bound task tabs, never infer URLs from similar titles.
static NSMutableArray *knownTabs;
static NSString *lastReadAddress;
static id webTabInWindow(id window,NSString *target,NSString *previous,CFAbsoluteTime deadline,BOOL *timedOut){
    int budget=320;
    NSMutableArray *tabs=[NSMutableArray array];
    webTabs((__bridge AXUIElementRef)window,0,&budget,tabs,deadline,timedOut);
    if(timedOut&&*timedOut)return nil;
    if(!knownTabs)knownTabs=[NSMutableArray array];
    id match=nil;
    for(id tab in tabs){
        if(CFAbsoluteTimeGetCurrent()>=deadline){
            if(timedOut)*timedOut=YES;
            return nil;
        }
        AXUIElementRef e=(__bridge AXUIElementRef)tab;
        NSString *role=attr(e,kAXRoleAttribute);
        if(![role isEqual:@"AXRadioButton"]&&![role isEqual:@"AXTab"])continue;
        NSString *address=webAddress(e);
        id selected=attr(e,kAXSelectedAttribute)?:attr(e,kAXValueAttribute);
        if([selected respondsToSelector:@selector(boolValue)]&&[selected boolValue]){
            if(previous&&(!address.length||[address isEqual:previous])){
                NSString *name=label(e);
                if(name.length){
                    // A tab may navigate more than once. Retain one binding per handle.
                    for(NSDictionary *saved in knownTabs.copy){
                        if([saved[@"tab"] isEqual:tab])[knownTabs removeObject:saved];
                    }
                    [knownTabs addObject:@{@"tab":tab,@"url":previous,@"title":name,@"window":window}];
                    if(knownTabs.count>48)[knownTabs removeObjectAtIndex:0];
                }
            }
        }
        // Background windows can have a selected tab before their AXWebArea loads.
        if([address isEqual:target])match=tab;
        else if(!address.length){
            for(NSDictionary *saved in knownTabs.reverseObjectEnumerator){
                if(!CFEqual((__bridge CFTypeRef)tab,(__bridge CFTypeRef)saved[@"tab"]))continue;
                // A verified tab can be detached into another window. Match the
                // exact AX handle and title, then bind the actual URL on read.
                if([saved[@"url"] isEqual:target]&&[saved[@"title"] isEqual:label(e)])match=tab;
                break;
            }
        }
    }
    return match;
}
// Return a local window/tab handle only. Other window URLs never leave this call.
static NSDictionary *webExisting(NSRunningApplication *app,NSString *target,NSString *previous,uint64_t epoch){
    if(!app||isSecureInputActive())return nil;
    CFAbsoluteTime deadline=CFAbsoluteTimeGetCurrent()+OD_AX_TIMEOUT_SEC;
    BOOL timedOut=NO;
    AXUIElementRef root=AXUIElementCreateApplication(app.processIdentifier);
    AXUIElementSetMessagingTimeout(root,OD_AX_TIMEOUT_SEC);
    id current=attr(root,kAXFocusedWindowAttribute)?:attr(root,kAXMainWindowAttribute);
    NSArray *windows=attr(root,kAXWindowsAttribute);
    CFRelease(root);
    if(!current)return nil;
    id local=webTabInWindow(current,target,previous,deadline,&timedOut);
    if(timedOut)return nil;
    if(local)return @{@"tab":local};
    int remaining=16;
    for(id other in windows){
        if(!od_live(epoch)||remaining--<=0||CFAbsoluteTimeGetCurrent()>=deadline)break;
        AXUIElementRef w=(__bridge AXUIElementRef)other;
        if([current isEqual:other]||![attr(w,kAXSubroleAttribute) isEqual:@"AXStandardWindow"]||
           [attr(w,kAXMinimizedAttribute) boolValue]||[attr(w,kAXModalAttribute) boolValue])continue;
        int budget=250;
        id area=webArea(w,0,&budget,deadline,&timedOut);
        if(timedOut)break;
        if(area&&[webAddress((__bridge AXUIElementRef)area) isEqual:target])
            return @{@"window":other,@"area":area};
        id tab=webTabInWindow(other,target,nil,deadline,&timedOut);
        if(timedOut)break;
        if(tab)return @{@"window":other,@"tab":tab};
    }
    return nil;
}
static id webActiveWindow(NSRunningApplication *app){
    if(!app||isSecureInputActive())return nil;
    AXUIElementRef root=AXUIElementCreateApplication(app.processIdentifier);
    AXUIElementSetMessagingTimeout(root,OD_AX_TIMEOUT_SEC);
    id window=attr(root,kAXFocusedWindowAttribute)?:attr(root,kAXMainWindowAttribute);
    CFRelease(root);
    return window;
}
// Verify trusted blank/new-tab evidence via AX (never treat arbitrary missing docs as blank).
static BOOL webWindowIsBlank(id window,id doc){
    if(doc&&webIsBlankUrl(webAddress((__bridge AXUIElementRef)doc)))return YES;
    if(!window)return NO;
    AXUIElementRef w=(__bridge AXUIElementRef)window;
    if(![attr(w,kAXSubroleAttribute) isEqual:@"AXStandardWindow"]||
       [attr(w,kAXMinimizedAttribute) boolValue]||[attr(w,kAXModalAttribute) boolValue])return NO;
    int budget=260;
    BOOL timedOut=NO;
    NSMutableArray *tabs=[NSMutableArray array];
    webTabs(w,0,&budget,tabs,CFAbsoluteTimeGetCurrent()+OD_AX_TIMEOUT_SEC,&timedOut);
    if(timedOut)return NO;
    for(id tab in tabs){
        AXUIElementRef t=(__bridge AXUIElementRef)tab;
        BOOL selected=[attr(t,kAXValueAttribute) boolValue]||[attr(t,kAXSelectedAttribute) boolValue];
        if(!selected)continue;
        NSString *tu=webAddress(t);
        if(tu.length)return webIsBlankUrl(tu);
        return webIsBlankTitle(label(t));
    }
    if(!tabs.count)return webIsBlankTitle(label(w));
    return NO;
}
static BOOL webFocusInsideWebArea(id focus){
    if(!isAXElement(focus))return NO;
    return webHasAncestorRole(
        focus,
        @"AXWebArea",
        12,
        ^id(id node){
            id parent=attr((__bridge AXUIElementRef)node,kAXParentAttribute);
            return isAXElement(parent)?parent:nil;
        },
        ^NSString *(id node){
            id role=attr((__bridge AXUIElementRef)node,kAXRoleAttribute);
            return [role isKindOfClass:NSString.class]?role:@"";
        }
    );
}
// Distinguish Chrome's passive default omnibox focus on a fresh blank/new-tab page
// from real user typing or page form editing. Safety-first: any recent keydown,
// non-blank omnibox text, secure field, or focus inside AXWebArea counts as real editing.
static BOOL webPassiveBlankOmnibox(NSRunningApplication *app,BOOL blankPage){
    if(!app||!blankPage||isSecureInputActive())return NO;
    if(NSProcessInfo.processInfo.systemUptime-atomic_load_explicit(&lastKeyInput,memory_order_relaxed)<1.2)return NO;
    AXUIElementRef root=AXUIElementCreateApplication(app.processIdentifier);
    AXUIElementSetMessagingTimeout(root,OD_AX_TIMEOUT_SEC);
    id focus=attr(root,kAXFocusedUIElementAttribute);
    CFRelease(root);
    if(!isAXElement(focus))return NO;
    AXUIElementRef f=(__bridge AXUIElementRef)focus;
    NSString *role=attr(f,kAXRoleAttribute);
    if(![role isEqual:@"AXTextField"]||secure(f)||webFocusInsideWebArea(focus))return NO;
    id rawVal=attr(f,kAXValueAttribute);
    NSString *val=[rawVal isKindOfClass:NSString.class]?[(NSString *)rawVal stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet]:@"";
    return !val.length||webIsBlankUrl(val);
}
static BOOL webHasVisibleWindow(NSRunningApplication *app){
    if(!app)return NO;
    AXUIElementRef root=AXUIElementCreateApplication(app.processIdentifier);
    AXUIElementSetMessagingTimeout(root,OD_AX_TIMEOUT_SEC);
    NSArray *windows=attr(root,kAXWindowsAttribute);
    CFRelease(root);
    for(id other in windows){
        AXUIElementRef w=(__bridge AXUIElementRef)other;
        if([attr(w,kAXSubroleAttribute) isEqual:@"AXStandardWindow"]&&
           ![attr(w,kAXMinimizedAttribute) boolValue]&&![attr(w,kAXModalAttribute) boolValue])return YES;
    }
    return NO;
}
static NSDictionary *webOpen(NSDictionary *r){
    if(isSecureInputActive())return fail(@"检测到系统安全输入模式，已停止读取。");
    NSURL *url=[NSURL URLWithString:r[@"url"]];
    NSString *bundle=webBundle(r);
    if(![url.scheme isEqual:@"https"]||!url.host.length||!bundle.length)return fail(@"浏览器地址不可用。");
    NSURL *path=[NSWorkspace.sharedWorkspace URLForApplicationWithBundleIdentifier:bundle];
    if(!path)return fail(@"找不到浏览器。");
    NSRunningApplication *app=[NSRunningApplication runningApplicationsWithBundleIdentifier:bundle].firstObject;
    uint64_t epoch=[r[@"epoch"] unsignedLongLongValue];
    if(!od_live(epoch))return fail(@"已取消。");
    BOOL hasWindows=webHasVisibleWindow(app);
    id activeWin=app?webActiveWindow(app):nil;
    id doc=webDocument(app);
    NSString *current=doc?webAddress((__bridge AXUIElementRef)doc):@"";
    BOOL hasDoc=doc!=nil&&current.length>0&&!webIsBlankUrl(current);
    BOOL blankPage=!hasDoc&&app&&hasWindows&&webWindowIsBlank(activeWin,doc);
    BOOL initialBlank=!r[@"before"]&&![r[@"resume"] boolValue]&&blankPage;
    BOOL passive1=initialBlank&&webPassiveBlankOmnibox(app,YES);
    BOOL editing=app&&webEditing(app)&&!passive1;
    BOOL reuse=hasDoc&&[current isEqual:url.absoluteString];
    NSString *previous=r[@"before"];
    @synchronized (NSRunningApplication.class) {
        if(!previous&&webPreviouslyBound(doc)&&[current isEqual:lastReadAddress])previous=current;
    }
    NSDictionary *candidate=(reuse||editing)?nil:webExisting(app,url.absoluteString,previous,epoch);
    BOOL knownTarget=NO;
    for(NSDictionary *saved in knownTabs.reverseObjectEnumerator){
        if([saved[@"url"] isEqual:url.absoluteString]){knownTarget=YES;break;}
    }
    id latestWin=app?webActiveWindow(app):nil;
    id latest=app?webDocument(app):nil;
    BOOL passive2=initialBlank&&webPassiveBlankOmnibox(app,YES);
    BOOL editingNow=editing||(app&&webEditing(app)&&!passive2);
    BOOL docStable=!app||!hasWindows||(hasDoc&&latest&&doc&&
        CFEqual((__bridge CFTypeRef)latest,(__bridge CFTypeRef)doc)&&
        [current isEqual:webAddress((__bridge AXUIElementRef)latest)]&&!editingNow);
    BOOL blankStable=blankPage&&activeWin&&latestWin&&
        CFEqual((__bridge CFTypeRef)activeWin,(__bridge CFTypeRef)latestWin)&&
        webWindowIsBlank(latestWin,latest)&&!editingNow;
    WebOpenState state={
        .appRunning=app!=nil,
        .hasWindows=hasWindows,
        .editing=editingNow,
        .passiveOmnibox=passive1||passive2,
        .hasDoc=hasDoc,
        .blankPage=blankPage,
        .blankStable=blankStable,
        .hasBefore=r[@"before"]!=nil,
        .beforeMatches=r[@"before"]!=nil&&[current isEqual:r[@"before"]],
        .reuse=reuse,
        .hasCandidate=candidate!=nil,
        .knownTarget=knownTarget,
        .docStable=docStable,
        .rescan=[r[@"rescan"] boolValue],
        .resume=[r[@"resume"] boolValue],
        .processRestart=NO,
        .previouslyBound=webPreviouslyBound(doc),
    };
    WebOpenDecision decision=webDecideOpen(state);
    if(decision==WEB_OPEN_STOP_EDITING)return fail(@"浏览器正在编辑（真实输入），停止导航。");
    if(decision==WEB_OPEN_STOP_URL_CHANGED)return fail(@"浏览器网址已改变，停止导航。");
    if(decision==WEB_OPEN_STOP_FOCUS_DRIFT)return fail(@"浏览器焦点或文档已漂移，停止导航。");
    if(decision==WEB_OPEN_TRANSIENT_FOCUS_DRIFT)return @{@"transient":@YES,@"reason":@"focus_drift"};
    // Final bounded cross-window dedup check immediately before opening a new tab.
    // Because webExisting can scan multiple windows, re-verify epoch, editing state,
    // current document/blank-window identity, and URL afterward before any switch or open dispatch.
    if(decision==WEB_OPEN_NEW_TAB&&app&&hasWindows&&!candidate){
        candidate=webExisting(app,url.absoluteString,previous,epoch);
        if(!od_live(epoch))return fail(@"已取消。");
        BOOL postPassive=initialBlank&&webPassiveBlankOmnibox(app,YES);
        if(webEditing(app)&&!postPassive)return fail(@"浏览器正在编辑（真实输入），停止导航。");
        if(blankPage){
            id afterWin=webActiveWindow(app);
            id afterDoc=webDocument(app);
            if(!afterWin||!activeWin||!CFEqual((__bridge CFTypeRef)afterWin,(__bridge CFTypeRef)activeWin)||
               !webWindowIsBlank(afterWin,afterDoc))
                return fail(@"浏览器焦点或文档已漂移，停止导航。");
        }else{
            id afterScan=webDocument(app);
            if(!afterScan&&!webEditing(app))return @{@"transient":@YES,@"reason":@"focus_drift"};
            if(!afterScan||!doc||!CFEqual((__bridge CFTypeRef)afterScan,(__bridge CFTypeRef)doc))
                return fail(@"浏览器焦点或文档已漂移，停止导航。");
            NSString *afterUrl=webAddress((__bridge AXUIElementRef)afterScan);
            if(![current isEqual:afterUrl])
                return fail(@"浏览器网址已改变，停止导航。");
        }
    }
    if(!od_live(epoch))return fail(@"已取消。");
    if(isSecureInputActive())return fail(@"检测到系统安全输入模式，已停止读取。");
    BOOL finalPassive=initialBlank&&webPassiveBlankOmnibox(app,YES);
    if(app&&webEditing(app)&&!finalPassive)return fail(@"浏览器正在编辑（真实输入），停止导航。");
    if(!webBeginNavigation(epoch,doc,r[@"before"]!=nil||[r[@"resume"] boolValue]))
        return fail(@"浏览器焦点或文档已漂移，停止导航。");
    id targetArea=(reuse&&doc)?doc:candidate[@"area"];
    if(candidate){
        if(!od_live(epoch))return fail(@"已取消。");
        if(candidate[@"window"]){
            AXUIElementRef window=(__bridge AXUIElementRef)candidate[@"window"];
            if(candidate[@"area"]){
                int budget=250;
                BOOL areaTimedOut=NO;
                id selected=webArea(window,0,&budget,CFAbsoluteTimeGetCurrent()+OD_AX_TIMEOUT_SEC,&areaTimedOut);
                if(areaTimedOut)return fail(@"浏览器辅助功能超时，停止切换。");
                if(![selected isEqual:candidate[@"area"]]||![webAddress((__bridge AXUIElementRef)selected) isEqual:url.absoluteString])
                    return fail(@"目标窗口已变化，停止切换。");
            }
            if(!od_live(epoch))return fail(@"已取消。");
            AXError raised=AXUIElementPerformAction(window,kAXRaiseAction);
            AXError main=AXUIElementSetAttributeValue(window,kAXMainAttribute,kCFBooleanTrue);
            if(raised!=kAXErrorSuccess&&main!=kAXErrorSuccess)return fail(@"无法切换到目标窗口。");
            reuse=YES;
        }
        if(candidate[@"tab"]){
            if(!od_live(epoch)||webEditing(app))return fail(@"已取消或正在编辑。");
            reuse=AXUIElementPerformAction((__bridge AXUIElementRef)candidate[@"tab"],kAXPressAction)==kAXErrorSuccess;
            if(!reuse)return fail(@"匹配的标签已变化，未重复打开。");
        }
    }
    if(targetArea)webBind(epoch,targetArea);
    if(reuse){
        if(!r[@"before"])[app activateWithOptions:0];
    }else{
        NSWorkspaceOpenConfiguration *cfg=[NSWorkspaceOpenConfiguration new];
        cfg.activates=!r[@"before"]||app.active;
        [NSWorkspace.sharedWorkspace openURLs:@[url] withApplicationAtURL:path configuration:cfg completionHandler:nil];
    }
    return @{@"browser":bundle,@"reused":webFlag(reuse),@"crossWindow":webFlag(candidate[@"window"]!=nil)};
}
static void webNodes(AXUIElementRef e,NSMutableArray *nodes,int depth,int *budget,uint64_t epoch,BOOL *loading,int group,int *sequence,CFAbsoluteTime deadline,BOOL *timedOut){
    if(depth>36||--*budget<0||nodes.count>=200||!od_live(epoch))return;
    if(CFAbsoluteTimeGetCurrent()>=deadline){
        if(timedOut)*timedOut=YES;
        return;
    }
    NSString *role=attr(e,kAXRoleAttribute);
    if([role isEqual:@"AXProgressIndicator"])*loading=YES;
    if(!role||[role isEqual:@"AXWebArea"]||[role isEqual:@"AXSecureTextField"]||[role containsString:@"TextField"]||
        [@[@"AXTextArea",@"AXComboBox",@"AXButton",@"AXCheckBox",@"AXMenu",@"AXRadioButton"] containsObject:role])return;
    NSString *sub=attr(e,kAXSubroleAttribute);
    if([sub isEqual:@"AXSecureTextField"])return;
    if([@[@"AXLandmarkNavigation",@"AXLandmarkBanner",@"AXLandmarkComplementary",@"AXLandmarkSearch",@"AXLandmarkContentInfo"] containsObject:sub])return;
    BOOL link=[role isEqual:@"AXLink"];
    BOOL article=[sub isEqual:@"AXDocumentArticle"];
    if(article||(!group&&([role isEqual:@"AXRow"]||[role isEqual:@"AXListItem"])))group=++*sequence;
    NSString *kind=article?@"article":link?@"link":[role isEqual:@"AXHeading"]?@"heading":
        [role isEqual:@"AXImage"]?@"image":@"text";
    NSString *name=@"";
    if([role isEqual:@"AXStaticText"]){
        id v=attr(e,kAXValueAttribute);
        if([v isKindOfClass:NSString.class])name=v;
    }else if(link||[role isEqual:@"AXHeading"]||[role isEqual:@"AXImage"]||[sub isEqual:@"AXDocumentArticle"]){
        name=label(e);
    }
    NSString *href=link?webAddress(e):@"";
    if(name.length||href.length){
        if(name.length>180)name=[name substringWithRange:[name rangeOfComposedCharacterSequencesForRange:NSMakeRange(0,180)]];
        [nodes addObject:@{@"text":name,@"url":href,@"kind":kind,@"group":@(group)}];
        if(link&&name.length)return;
    }
    for(id c in attr(e,kAXChildrenAttribute)){
        if(*budget<=0||nodes.count>=200||!od_live(epoch))break;
        if(CFAbsoluteTimeGetCurrent()>=deadline){
            if(timedOut)*timedOut=YES;
            break;
        }
        webNodes((__bridge AXUIElementRef)c,nodes,depth+1,budget,epoch,loading,group,sequence,deadline,timedOut);
        if(timedOut&&*timedOut)break;
    }
}
static NSRunningApplication *webRunningApp(NSString *bundle){
    if(![bundle isKindOfClass:NSString.class]||!bundle.length)return nil;
    NSRunningApplication *(^lookup)(void)=^NSRunningApplication *{
        NSRunningApplication *found=[NSRunningApplication runningApplicationsWithBundleIdentifier:bundle].firstObject;
        if(found)return found;
        for(NSRunningApplication *a in NSWorkspace.sharedWorkspace.runningApplications){
            if([a.bundleIdentifier isEqual:bundle])return a;
        }
        return nil;
    };
    if([NSThread isMainThread])return lookup();
    __block NSRunningApplication *result=nil;
    dispatch_sync(dispatch_get_main_queue(), ^{ result=lookup(); });
    return result;
}
static NSDictionary *webRead(NSDictionary *r){
    // Switching apps does not change the selected browser document.
    // Never enumerate background tabs or read content outside the requested URL.
    if(isSecureInputActive())return fail(@"检测到系统安全输入模式，已停止读取。");
    NSRunningApplication *app=webRunningApp(r[@"browser"]);
    if(!app)return @{@"pending":@YES,@"transient":@YES,@"reason":@"browser_unavailable"};
    id doc=webDocument(app);
    if(!doc)return @{@"pending":@YES,@"transient":@YES,@"reason":@"focus_drift"};
    AXUIElementRef e=(__bridge AXUIElementRef)doc;
    NSString *address=webAddress(e);
    if(!address.length)return @{@"pending":@YES,@"transient":@YES,@"reason":@"focus_drift"};
    if(![address isEqual:r[@"expected"]])return @{@"url":address,@"reason":@"url_changed"};
    if(!webBind([r[@"epoch"] unsignedLongLongValue],doc))
        return fail(@"浏览器焦点或文档已漂移，查询已停止。");
    NSString *title=label(e);
    if(webEditing(app))return fail(@"浏览器正在编辑（真实输入），网页查询已停止。");
    if([r[@"check"] boolValue])return @{@"url":address,@"title":title};
    NSMutableArray *nodes=[NSMutableArray array];
    int budget=1150,sequence=0;
    BOOL loading=NO,timedOut=NO;
    CFAbsoluteTime deadline=CFAbsoluteTimeGetCurrent()+OD_AX_TIMEOUT_SEC;
    for(id c in attr(e,kAXChildrenAttribute)){
        if(CFAbsoluteTimeGetCurrent()>=deadline){timedOut=YES;break;}
        webNodes((__bridge AXUIElementRef)c,nodes,0,&budget,[r[@"epoch"] unsignedLongLongValue],&loading,0,&sequence,deadline,&timedOut);
        if(timedOut)break;
    }
    if(timedOut)return @{@"pending":@YES,@"transient":@YES,@"reason":@"ax_timeout"};
    if(isSecureInputActive())return fail(@"检测到系统安全输入模式，已停止读取。");
    id active=webDocument(app);
    if(!active&&!webEditing(app))return @{@"transient":@YES,@"pending":@YES,@"reason":@"focus_drift"};
    if(webEditing(app))return fail(@"浏览器正在编辑（真实输入），网页查询已停止。");
    if(!active||!CFEqual(e,(__bridge AXUIElementRef)active))
        return fail(@"浏览器焦点或文档已漂移，网页查询已停止。");
    if(![address isEqual:webAddress((__bridge AXUIElementRef)active)])
        return fail(@"浏览器网址已改变，网页查询已停止。");
    @synchronized (NSRunningApplication.class) {
        if(od_live([r[@"epoch"] unsignedLongLongValue]))lastReadAddress=address;
    }
    // Bind at the verified destination too, before the user switches away.
    // Store no tab content. Recheck document identity before indexing.
    if([r[@"remember"] boolValue]){
        uint64_t rememberEpoch=[r[@"epoch"] unsignedLongLongValue];
        dispatch_async(dispatch_get_main_queue(), ^{
            if(isSecureInputActive()||!od_live(rememberEpoch)||!webPreviouslyBound(doc)||
               ![webDocument(app) isEqual:doc]||![webAddress((__bridge AXUIElementRef)doc) isEqual:address])return;
            AXUIElementRef root=AXUIElementCreateApplication(app.processIdentifier);
            AXUIElementSetMessagingTimeout(root,OD_AX_TIMEOUT_SEC);
            id window=attr(root,kAXFocusedWindowAttribute)?:attr(root,kAXMainWindowAttribute);
            CFRelease(root);
            BOOL remTimedOut=NO;
            if(isAXElement(window))webTabInWindow(window,@"",address,CFAbsoluteTimeGetCurrent()+OD_AX_TIMEOUT_SEC,&remTimedOut);
        });
    }
    return @{@"url":address,@"title":title,@"nodes":nodes,@"loading":@(loading)};
}
