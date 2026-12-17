// Read one active top-level web area. No screenshots, keyboard events,
// JavaScript execution, form values, or profile/history access.
#include "WebDocument.inc"
static NSString *webAddress(AXUIElementRef e){
    id u=attr(e,kAXURLAttribute);
    if([u isKindOfClass:NSURL.class])return [u absoluteString];
    return [u isKindOfClass:NSString.class]?u:@"";
}
static id webArea(AXUIElementRef e,int depth,int *budget){
    if(!e||depth>18||--*budget<0)return nil;
    NSString *role=attr(e,kAXRoleAttribute);
    if([role isEqual:@"AXWebArea"])return (__bridge id)e;
    if([@[@"AXToolbar",@"AXTabGroup",@"AXMenuBar",@"AXButton",@"AXTextField"] containsObject:role])return nil;
    for(id child in [attr(e,kAXChildrenAttribute) reverseObjectEnumerator]){
        id found=webArea((__bridge AXUIElementRef)child,depth+1,budget);
        if(found)return found;
    }
    return nil;
}
static id webDocument(NSRunningApplication *app){
    if(!app)return nil;
    AXUIElementRef root=AXUIElementCreateApplication(app.processIdentifier);
    AXUIElementSetMessagingTimeout(root,0.6);
    AXUIElementSetAttributeValue(root,CFSTR("AXManualAccessibility"),kCFBooleanTrue);
    id window=attr(root,kAXFocusedWindowAttribute)?:attr(root,kAXMainWindowAttribute);
    CFRelease(root);
    int budget=250;
    return webArea((__bridge AXUIElementRef)window,0,&budget);
}
static NSString *webBundle(NSDictionary *r){
    NSString *bundle=r[@"browser"];
    if([bundle isEqual:@"default"])
        return [NSBundle bundleWithURL:[NSWorkspace.sharedWorkspace URLForApplicationToOpenURL:
            [NSURL URLWithString:@"https://example.org/"]]].bundleIdentifier;
    return bundle;
}
static BOOL webEditing(NSRunningApplication *app){
    AXUIElementRef root=AXUIElementCreateApplication(app.processIdentifier);
    AXUIElementSetMessagingTimeout(root,0.6);
    id focus=attr(root,kAXFocusedUIElementAttribute);
    CFRelease(root);
    if(!focus)return NO;
    NSString *role=attr((__bridge AXUIElementRef)focus,kAXRoleAttribute);
    return [role containsString:@"TextField"]||[role isEqual:@"AXTextArea"]||[role isEqual:@"AXComboBox"];
}
// Never descend into page contents while looking for a tab.
static void webTabs(AXUIElementRef e,int depth,int *budget,NSMutableArray *tabs){
    if(!e||depth>14||--*budget<0||tabs.count>=100)return;
    NSString *role=attr(e,kAXRoleAttribute);
    if(!role||[role isEqual:@"AXWebArea"]||[role isEqual:@"AXButton"]||
       [role isEqual:@"AXTextField"]||[role isEqual:@"AXMenuBar"])return;
    if([role isEqual:@"AXRadioButton"]&&[attr(e,kAXSubroleAttribute) isEqual:@"AXTabButton"]){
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
        webTabs((__bridge AXUIElementRef)child,depth+1,budget,tabs);
    }
}
// Main-thread only. Some browsers don't expose URLs on tab buttons. Cache
// only previously bound task tabs, never infer URLs from similar titles.
static NSMutableArray *knownTabs;
static NSString *lastReadAddress;
static id webTabInWindow(id window,NSString *target,NSString *previous){
    int budget=210;
    NSMutableArray *tabs=[NSMutableArray array];
    webTabs((__bridge AXUIElementRef)window,0,&budget,tabs);
    if(!knownTabs)knownTabs=[NSMutableArray array];
    id match=nil;
    for(id tab in tabs){
        AXUIElementRef e=(__bridge AXUIElementRef)tab;
        NSString *role=attr(e,kAXRoleAttribute);
        if(![role isEqual:@"AXRadioButton"]&&![role isEqual:@"AXTab"])continue;
        NSString *address=webAddress(e);
        id selected=attr(e,kAXSelectedAttribute)?:attr(e,kAXValueAttribute);
        if([selected respondsToSelector:@selector(boolValue)]&&[selected boolValue]){
            if(previous&&(!address.length||[address isEqual:previous])){
                NSString *name=label(e);
                if(name.length){
                    [knownTabs addObject:@{@"tab":tab,@"url":previous,@"title":name,@"window":window}];
                    if(knownTabs.count>16)[knownTabs removeObjectAtIndex:0];
                }
            }
        }else if([address isEqual:target])match=tab;
        else if(!address.length){
            for(NSDictionary *saved in knownTabs.reverseObjectEnumerator){
                if(!CFEqual((__bridge CFTypeRef)tab,(__bridge CFTypeRef)saved[@"tab"]))continue;
                if([saved[@"window"] isEqual:window]&&[saved[@"url"] isEqual:target]&&[saved[@"title"] isEqual:label(e)])match=tab;
                break;
            }
        }
    }
    return match;
}
// Return a local window/tab handle only. Other window URLs never leave this call.
static NSDictionary *webExisting(NSRunningApplication *app,NSString *target,NSString *previous,uint64_t epoch){
    if(!app)return nil;
    AXUIElementRef root=AXUIElementCreateApplication(app.processIdentifier);
    AXUIElementSetMessagingTimeout(root,0.4);
    id current=attr(root,kAXFocusedWindowAttribute)?:attr(root,kAXMainWindowAttribute);
    NSArray *windows=attr(root,kAXWindowsAttribute);
    CFRelease(root);
    if(!current)return nil;
    id local=webTabInWindow(current,target,previous);
    if(local)return @{@"tab":local};
    int remaining=8;
    for(id other in windows){
        if(!od_live(epoch)||remaining--<=0)break;
        AXUIElementRef w=(__bridge AXUIElementRef)other;
        if([current isEqual:other]||![attr(w,kAXSubroleAttribute) isEqual:@"AXStandardWindow"]||
           [attr(w,kAXMinimizedAttribute) boolValue]||[attr(w,kAXModalAttribute) boolValue])continue;
        int budget=250;
        id area=webArea(w,0,&budget);
        if(area&&[webAddress((__bridge AXUIElementRef)area) isEqual:target])
            return @{@"window":other,@"area":area};
        id tab=webTabInWindow(other,target,nil);
        if(tab)return @{@"window":other,@"tab":tab};
    }
    return nil;
}
static NSDictionary *webOpen(NSDictionary *r){
    NSURL *url=[NSURL URLWithString:r[@"url"]];
    NSString *bundle=webBundle(r);
    if(![url.scheme isEqual:@"https"]||!url.host.length||!bundle.length)return fail(@"浏览器地址不可用。");
    NSURL *path=[NSWorkspace.sharedWorkspace URLForApplicationWithBundleIdentifier:bundle];
    if(!path)return fail(@"找不到浏览器。");
    NSRunningApplication *app=[NSRunningApplication runningApplicationsWithBundleIdentifier:bundle].firstObject;
    uint64_t epoch=[r[@"epoch"] unsignedLongLongValue];
    id doc=webDocument(app);
    NSString *current=doc?webAddress((__bridge AXUIElementRef)doc):@"";
    if(r[@"before"]&&(![current isEqual:r[@"before"]]||webEditing(app)))
        return fail(@"浏览器页面已切换，停止导航。");
    if(!od_live(epoch))return fail(@"已取消。");
    BOOL reuse=[current isEqual:url.absoluteString];
    NSString *previous=r[@"before"];
    @synchronized (NSRunningApplication.class) {
        if(!previous&&webPreviouslyBound(doc)&&[current isEqual:lastReadAddress])previous=current;
    }
    NSDictionary *candidate=reuse?nil:webExisting(app,url.absoluteString,previous,epoch);
    if(r[@"before"]||candidate){
        id latest=webDocument(app);
        if(!latest||!doc||!CFEqual((__bridge CFTypeRef)latest,(__bridge CFTypeRef)doc)||
           ![current isEqual:webAddress((__bridge AXUIElementRef)latest)]||webEditing(app))
            return fail(@"浏览器状态已改变，停止导航。");
    }
    if(!webBeginNavigation(epoch,doc,r[@"before"]!=nil))
        return fail(@"选中的网页文档已切换，停止导航。");
    if(candidate){
        if(!od_live(epoch))return fail(@"已取消。");
        if(candidate[@"window"]){
            AXUIElementRef window=(__bridge AXUIElementRef)candidate[@"window"];
            if(candidate[@"area"]){
                int budget=250;
                id selected=webArea(window,0,&budget);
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
            if(!reuse&&candidate[@"window"])return fail(@"目标窗口的标签已变化。");
        }
    }
    if(reuse){
        if(!r[@"before"])[app activateWithOptions:0];
    }else{
        NSWorkspaceOpenConfiguration *cfg=[NSWorkspaceOpenConfiguration new];
        cfg.activates=!r[@"before"]||app.active;
        [NSWorkspace.sharedWorkspace openURLs:@[url] withApplicationAtURL:path configuration:cfg completionHandler:nil];
    }
    return @{@"browser":bundle,@"reused":@(reuse),@"crossWindow":@(candidate[@"window"]!=nil)};
}
static void webNodes(AXUIElementRef e,NSMutableArray *nodes,int depth,int *budget,uint64_t epoch,BOOL *loading,int group,int *sequence){
    if(depth>36||--*budget<0||nodes.count>=200||!od_live(epoch))return;
    NSString *role=attr(e,kAXRoleAttribute);
    if([role isEqual:@"AXProgressIndicator"])*loading=YES;
    if(!role||[role isEqual:@"AXWebArea"]||[role containsString:@"TextField"]||
        [@[@"AXTextArea",@"AXComboBox",@"AXButton",@"AXCheckBox",@"AXMenu",@"AXRadioButton"] containsObject:role])return;
    NSString *sub=attr(e,kAXSubroleAttribute);
    if([@[@"AXLandmarkNavigation",@"AXLandmarkBanner",@"AXLandmarkComplementary",@"AXLandmarkSearch",@"AXLandmarkContentInfo"] containsObject:sub])return;
    BOOL link=[role isEqual:@"AXLink"];
    BOOL article=[sub isEqual:@"AXDocumentArticle"];
    if(article||[role isEqual:@"AXRow"]||[role isEqual:@"AXListItem"])group=++*sequence;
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
        webNodes((__bridge AXUIElementRef)c,nodes,depth+1,budget,epoch,loading,group,sequence);
    }
}
static NSDictionary *webRead(NSDictionary *r){
    // Switching apps does not change the selected browser document.
    // Never enumerate background tabs or read content outside the requested URL.
    NSRunningApplication *app=[NSRunningApplication runningApplicationsWithBundleIdentifier:r[@"browser"]].firstObject;
    if(!app)return @{@"pending":@YES};
    id doc=webDocument(app);
    if(!doc)return @{@"pending":@YES};
    AXUIElementRef e=(__bridge AXUIElementRef)doc;
    NSString *address=webAddress(e);
    if(!address.length)return @{@"pending":@YES};
    if(![address isEqual:r[@"expected"]])return @{@"url":address};
    if(!webBind([r[@"epoch"] unsignedLongLongValue],doc))
        return fail(@"选中的网页文档已切换，查询已停止。");
    NSString *title=label(e);
    if(webEditing(app))return fail(@"浏览器正在编辑，网页查询已停止。");
    if([r[@"check"] boolValue])return @{@"url":address,@"title":title};
    NSMutableArray *nodes=[NSMutableArray array];
    int budget=1150,sequence=0;
    BOOL loading=NO;
    for(id c in attr(e,kAXChildrenAttribute))
        webNodes((__bridge AXUIElementRef)c,nodes,0,&budget,[r[@"epoch"] unsignedLongLongValue],&loading,0,&sequence);
    id active=webDocument(app);
    if(!active||![address isEqual:webAddress((__bridge AXUIElementRef)active)]||webEditing(app))
        return fail(@"选中的网页已变化或正在编辑，网页查询已停止。");
    if(!CFEqual(e,(__bridge AXUIElementRef)active))return fail(@"读取时网页文档已切换。");
    @synchronized (NSRunningApplication.class) {
        if(od_live([r[@"epoch"] unsignedLongLongValue]))lastReadAddress=address;
    }
    return @{@"url":address,@"title":title,@"nodes":nodes,@"loading":@(loading)};
}
