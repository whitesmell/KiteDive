// webOpen runs on the main thread, webRead on a worker. Keep one local
// accessibility reference per navigation. Never send it to the gateway.
static id boundWebArea;
static uint64_t boundWebEpoch;

// In Objective-C, boxing an && or != expression can serialize as 0/1.
// The Rust protocol requires JSON booleans, including for false.
static NSNumber *webFlag(BOOL value) {
    return value ? @YES : @NO;
}

static BOOL webPreviouslyBound(id area) {
    @synchronized (NSRunningApplication.class) {
        return area && boundWebArea &&
            CFEqual((__bridge CFTypeRef)area, (__bridge CFTypeRef)boundWebArea);
    }
}

static BOOL webBind(uint64_t epoch, id area) {
    @synchronized (NSRunningApplication.class) {
        if (!area || !od_live(epoch) || boundWebEpoch != epoch) return NO;
        if (!boundWebArea) boundWebArea = area;
        return CFEqual((__bridge CFTypeRef)boundWebArea, (__bridge CFTypeRef)area);
    }
}

static BOOL webBeginNavigation(uint64_t epoch, id area, BOOL follow) {
    @synchronized (NSRunningApplication.class) {
        if (!od_live(epoch)) return NO;
        if (follow && (boundWebEpoch != epoch || !boundWebArea || !area ||
            !CFEqual((__bridge CFTypeRef)boundWebArea, (__bridge CFTypeRef)area))) return NO;
        boundWebArea = nil;
        boundWebEpoch = epoch;
        return YES;
    }
}

// Strict resume-time document identity binding:
// - If a document is already bound in this process (by webOpen reuse/cross-window target
//   or by webRead), `area` MUST match that exact AX identity even when pendingNavigation=YES.
// - Only when no document is bound yet (fresh processRestart, or an in-flight new-tab open
//   paused before first webRead), bind `area` to `epoch` so webOpen MUST still verify it.
static BOOL webBindResumed(uint64_t epoch, id area, BOOL processRestart, BOOL pendingNavigation) {
    @synchronized (NSRunningApplication.class) {
        if (!area || !od_live(epoch)) return NO;
        if (boundWebArea) {
            if (!CFEqual((__bridge CFTypeRef)boundWebArea, (__bridge CFTypeRef)area)) return NO;
            boundWebEpoch = epoch;
            return YES;
        }
        if (!processRestart && !pendingNavigation) return NO;
        boundWebArea = area;
        boundWebEpoch = epoch;
        return YES;
    }
}

typedef enum {
    WEB_OPEN_NEW_TAB = 0,
    WEB_OPEN_REUSE = 1,
    WEB_OPEN_TRANSIENT_FOCUS_DRIFT = 2,
    WEB_OPEN_STOP_EDITING = 3,
    WEB_OPEN_STOP_URL_CHANGED = 4,
    WEB_OPEN_STOP_FOCUS_DRIFT = 5,
} WebOpenDecision;

typedef struct {
    BOOL appRunning;
    BOOL hasWindows;
    BOOL editing;
    BOOL passiveOmnibox;
    BOOL hasDoc;
    BOOL blankPage;
    BOOL blankStable;
    BOOL hasBefore;
    BOOL beforeMatches;
    BOOL reuse;
    BOOL hasCandidate;
    BOOL knownTarget;
    BOOL docStable;
    BOOL rescan;
    BOOL resume;
    BOOL processRestart;
    BOOL previouslyBound;
} WebOpenState;

// Walk an AX ancestor chain while keeping the current node strongly retained under ARC.
// Prevents dangling AXUIElementRef pointers across loop iterations and guards against cycles.
static BOOL webHasAncestorRole(
    id start,
    NSString *targetRole,
    int maxDepth,
    id (^nextParent)(id node),
    NSString *(^readRole)(id node)
) {
    id cur = start;
    for (int depth = 0; depth < maxDepth && cur; depth++) {
        id parent = nextParent(cur);
        if (!parent || CFEqual((__bridge CFTypeRef)cur, (__bridge CFTypeRef)parent)) break;
        if ([readRole(parent) isEqual:targetRole]) return YES;
        cur = parent;
    }
    return NO;
}

static BOOL webIsBlankUrl(NSString *url) {
    if (!url.length) return NO;
    NSString *lower = [url stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet].lowercaseString;
    if ([lower isEqual:@"about:blank"] || [lower isEqual:@"about:newtab"] ||
        [lower isEqual:@"favorites://"] || [lower isEqual:@"favorites:///"] ||
        [lower isEqual:@"chrome://newtab"] || [lower isEqual:@"chrome://newtab/"] ||
        [lower isEqual:@"chrome://new-tab-page"] || [lower isEqual:@"chrome://new-tab-page/"]) {
        return YES;
    }
    return NO;
}

static BOOL webIsBlankTitle(NSString *title) {
    if (!title.length) return NO;
    NSString *t = [title stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet].lowercaseString;
    for (NSString *suffix in @[@" - google chrome", @" — google chrome", @" - chrome", @" - safari", @" — safari"]) {
        if ([t hasSuffix:suffix]) {
            t = [[t substringToIndex:t.length - suffix.length]
                stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
            break;
        }
    }
    return [@[@"about:blank", @"untitled", @"无标题", @"new tab", @"新标签页", @"start page", @"起始页"] containsObject:t];
}

// Shared production open-navigation decision logic.
// Missing or unstable documents while browser windows exist NEVER reuse or open a new tab,
// EXCEPT when initial navigation observes verified, stable blank/new-tab evidence
// (still enforcing editing stop, cross-window dedup, and known-target rescan).
static WebOpenDecision webDecideOpen(WebOpenState s) {
    if (s.editing && (s.hasBefore || s.resume || s.hasCandidate || s.hasDoc || s.blankPage))
        return WEB_OPEN_STOP_EDITING;
    if (s.hasBefore && !s.hasDoc)
        return WEB_OPEN_TRANSIENT_FOCUS_DRIFT;
    if (s.hasBefore && !s.beforeMatches)
        return WEB_OPEN_STOP_URL_CHANGED;
    if (s.resume) {
        if (!s.hasDoc) return WEB_OPEN_TRANSIENT_FOCUS_DRIFT;
        if (!s.reuse) return WEB_OPEN_STOP_URL_CHANGED;
        // resumePage has already verified and bound the target AX document;
        // webOpen MUST NEVER bypass document identity check by URL alone.
        if (!s.previouslyBound) return WEB_OPEN_STOP_FOCUS_DRIFT;
    }
    if (s.appRunning && s.hasWindows && !s.hasDoc) {
        if (!s.blankPage)
            return WEB_OPEN_TRANSIENT_FOCUS_DRIFT;
        if (!s.blankStable)
            return s.rescan ? WEB_OPEN_STOP_FOCUS_DRIFT : WEB_OPEN_TRANSIENT_FOCUS_DRIFT;
        // Passive default omnibox focus on a fresh blank tab requires one brief recheck
        // before dispatch to ensure the user is not mid-keystroke.
        if (s.passiveOmnibox && !s.rescan)
            return WEB_OPEN_TRANSIENT_FOCUS_DRIFT;
        if (!s.hasCandidate && s.knownTarget && !s.rescan)
            return WEB_OPEN_TRANSIENT_FOCUS_DRIFT;
        return s.hasCandidate ? WEB_OPEN_REUSE : WEB_OPEN_NEW_TAB;
    }
    if (s.appRunning && s.hasWindows && !s.docStable)
        return (s.hasBefore || s.rescan) ? WEB_OPEN_STOP_FOCUS_DRIFT : WEB_OPEN_TRANSIENT_FOCUS_DRIFT;
    if (!s.reuse && !s.hasCandidate && s.appRunning && s.knownTarget && !s.rescan)
        return WEB_OPEN_TRANSIENT_FOCUS_DRIFT;
    if (s.reuse || s.hasCandidate)
        return WEB_OPEN_REUSE;
    return WEB_OPEN_NEW_TAB;
}
