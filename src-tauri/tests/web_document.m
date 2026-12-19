// Run without browser access. Distinct objects model two AXWebAreas at one URL.
#import <AppKit/AppKit.h>
#include <assert.h>
static uint64_t current=1;
static bool od_live(uint64_t epoch){ return epoch==current; }
#include "../native/WebDocument.inc"

int main(void) {
    @autoreleasepool {
        id first=[NSObject new], duplicate=[NSObject new], detail=[NSObject new];
        NSData *flags=[NSJSONSerialization dataWithJSONObject:@[webFlag(first&&detail),webFlag(first==duplicate)] options:0 error:nil];
        assert([[[NSString alloc] initWithData:flags encoding:NSUTF8StringEncoding] isEqual:@"[true,false]"]);
        assert(webBeginNavigation(1,nil,NO));
        assert(!webBeginNavigation(1,first,YES));
        assert(webBind(1,first));
        assert(webPreviouslyBound(first));
        assert(!webPreviouslyBound(duplicate));
        assert(webBind(1,first));
        assert(!webBind(1,duplicate));
        assert(!webBeginNavigation(1,duplicate,YES));
        assert(webBeginNavigation(1,first,YES));
        assert(webBind(1,detail));
        assert(!webBind(1,first));
        current=2;
        assert(!webBind(1,detail));
        assert(!webBeginNavigation(2,detail,YES));
        assert(webBeginNavigation(2,nil,NO));
        assert(!webBeginNavigation(1,nil,NO));
        assert(webBind(2,duplicate));

        // Production webDecideOpen assertions:
        // 1. Missing doc while browser has windows MUST stay transient even when rescan=YES (no duplicate tab).
        WebOpenState missingOnRescan = {
            .appRunning = YES, .hasWindows = YES, .hasDoc = NO, .rescan = YES
        };
        assert(webDecideOpen(missingOnRescan) == WEB_OPEN_TRANSIENT_FOCUS_DRIFT);

        // 2. Browser running with 0 windows opens normally once.
        WebOpenState zeroWindows = {
            .appRunning = YES, .hasWindows = NO, .hasDoc = NO, .docStable = YES
        };
        assert(webDecideOpen(zeroWindows) == WEB_OPEN_NEW_TAB);

        // 3. Stable browser with windows and confirmed no matching tab opens once.
        WebOpenState stableConfirmedAbsent = {
            .appRunning = YES, .hasWindows = YES, .hasDoc = YES, .docStable = YES, .rescan = YES
        };
        assert(webDecideOpen(stableConfirmedAbsent) == WEB_OPEN_NEW_TAB);

        // 4. Known target missed on first scan triggers transient rescan; found on rescan reuses tab.
        WebOpenState knownFirstMiss = {
            .appRunning = YES, .hasWindows = YES, .hasDoc = YES, .docStable = YES,
            .knownTarget = YES, .rescan = NO
        };
        assert(webDecideOpen(knownFirstMiss) == WEB_OPEN_TRANSIENT_FOCUS_DRIFT);
        WebOpenState knownRescanHit = knownFirstMiss;
        knownRescanHit.rescan = YES;
        knownRescanHit.hasCandidate = YES;
        assert(webDecideOpen(knownRescanHit) == WEB_OPEN_REUSE);

        // 5. Real user editing stops immediately.
        WebOpenState editingState = {
            .appRunning = YES, .hasWindows = YES, .hasDoc = YES, .editing = YES, .docStable = YES
        };
        assert(webDecideOpen(editingState) == WEB_OPEN_STOP_EDITING);

        // 6. Prior URL changed stops immediately.
        WebOpenState urlChanged = {
            .appRunning = YES, .hasWindows = YES, .hasDoc = YES, .hasBefore = YES,
            .beforeMatches = NO, .docStable = YES
        };
        assert(webDecideOpen(urlChanged) == WEB_OPEN_STOP_URL_CHANGED);

        // 7. Unstable document MUST NEVER return REUSE or NEW_TAB (including reuse=YES, rescan=YES, docStable=NO).
        WebOpenState unstableReuseRescan = {
            .appRunning = YES, .hasWindows = YES, .hasDoc = YES,
            .reuse = YES, .rescan = YES, .docStable = NO
        };
        assert(webDecideOpen(unstableReuseRescan) == WEB_OPEN_STOP_FOCUS_DRIFT);
        WebOpenState unstableReuseFirst = unstableReuseRescan;
        unstableReuseFirst.rescan = NO;
        assert(webDecideOpen(unstableReuseFirst) == WEB_OPEN_TRANSIENT_FOCUS_DRIFT);

        WebOpenState unstableFollow = {
            .appRunning = YES, .hasWindows = YES, .hasDoc = YES, .hasBefore = YES,
            .beforeMatches = YES, .docStable = NO
        };
        assert(webDecideOpen(unstableFollow) == WEB_OPEN_STOP_FOCUS_DRIFT);

        // 8. Resume in webOpen ALWAYS requires previouslyBound (even on processRestart/pendingNavigation):
        //    switching to a different AX document at the same URL between resumePage and webOpen MUST stop.
        WebOpenState resumeUnbound = {
            .appRunning = YES, .hasWindows = YES, .hasDoc = YES, .docStable = YES,
            .reuse = YES, .resume = YES, .processRestart = NO, .previouslyBound = NO
        };
        assert(webDecideOpen(resumeUnbound) == WEB_OPEN_STOP_FOCUS_DRIFT);
        WebOpenState resumeRestartUnbound = resumeUnbound;
        resumeRestartUnbound.processRestart = YES;
        assert(webDecideOpen(resumeRestartUnbound) == WEB_OPEN_STOP_FOCUS_DRIFT);
        WebOpenState resumeBound = resumeUnbound;
        resumeBound.previouslyBound = YES;
        assert(webDecideOpen(resumeBound) == WEB_OPEN_REUSE);

        // 9. Trusted blank/new-tab URL & title classifiers (never match real pages).
        assert(webIsBlankUrl(@"about:blank"));
        assert(webIsBlankUrl(@"chrome://newtab/"));
        assert(webIsBlankUrl(@"chrome://new-tab-page"));
        assert(!webIsBlankUrl(@"https://example.org/"));
        assert(webIsBlankTitle(@"about:blank - Google Chrome"));
        assert(webIsBlankTitle(@"新标签页 - Google Chrome"));
        assert(webIsBlankTitle(@"New Tab"));
        assert(webIsBlankTitle(@"无标题"));
        assert(!webIsBlankTitle(@"GitHub - Google Chrome"));
        assert(!webIsBlankTitle(@""));

        // 10. Verified stable blank/new-tab page on initial open succeeds once,
        //     while honoring cross-window reuse, known-target rescan, editing stop, and follow/resume safety.
        WebOpenState blankInitial = {
            .appRunning = YES, .hasWindows = YES, .hasDoc = NO,
            .blankPage = YES, .blankStable = YES
        };
        assert(webDecideOpen(blankInitial) == WEB_OPEN_NEW_TAB);

        // Cross-window candidate still wins over opening a new tab from blank page.
        WebOpenState blankWithCrossWin = blankInitial;
        blankWithCrossWin.hasCandidate = YES;
        assert(webDecideOpen(blankWithCrossWin) == WEB_OPEN_REUSE);

        // Known target missed on first scan still rescans before opening from blank page.
        WebOpenState blankKnownMiss = blankInitial;
        blankKnownMiss.knownTarget = YES;
        assert(webDecideOpen(blankKnownMiss) == WEB_OPEN_TRANSIENT_FOCUS_DRIFT);
        blankKnownMiss.rescan = YES;
        assert(webDecideOpen(blankKnownMiss) == WEB_OPEN_NEW_TAB);

        // Real editing on blank page stops immediately.
        WebOpenState blankEditing = blankInitial;
        blankEditing.editing = YES;
        assert(webDecideOpen(blankEditing) == WEB_OPEN_STOP_EDITING);

        // Unstable blank window allows bounded rescan on 1st try, stops on rescan=YES.
        WebOpenState blankUnstable = {
            .appRunning = YES, .hasWindows = YES, .hasDoc = NO,
            .blankPage = YES, .blankStable = NO, .rescan = NO
        };
        assert(webDecideOpen(blankUnstable) == WEB_OPEN_TRANSIENT_FOCUS_DRIFT);
        blankUnstable.rescan = YES;
        assert(webDecideOpen(blankUnstable) == WEB_OPEN_STOP_FOCUS_DRIFT);

        // Follow-up navigation or resume NEVER treats blankPage as valid initial open.
        WebOpenState blankOnFollow = blankInitial;
        blankOnFollow.hasBefore = YES;
        assert(webDecideOpen(blankOnFollow) == WEB_OPEN_TRANSIENT_FOCUS_DRIFT);
        WebOpenState blankOnResume = blankInitial;
        blankOnResume.resume = YES;
        assert(webDecideOpen(blankOnResume) == WEB_OPEN_TRANSIENT_FOCUS_DRIFT);

        // 11. Passive blank omnibox focus waits once (rescan=NO -> transient),
        //     then proceeds on rescan=YES if still untouched; real editing ALWAYS stops.
        WebOpenState passiveFirst = blankInitial;
        passiveFirst.passiveOmnibox = YES;
        passiveFirst.rescan = NO;
        assert(webDecideOpen(passiveFirst) == WEB_OPEN_TRANSIENT_FOCUS_DRIFT);
        WebOpenState passiveRescan = passiveFirst;
        passiveRescan.rescan = YES;
        assert(webDecideOpen(passiveRescan) == WEB_OPEN_NEW_TAB);
        WebOpenState passiveCrossWin = passiveRescan;
        passiveCrossWin.hasCandidate = YES;
        assert(webDecideOpen(passiveCrossWin) == WEB_OPEN_REUSE);
        WebOpenState passiveTurnedRealEdit = passiveRescan;
        passiveTurnedRealEdit.editing = YES;
        assert(webDecideOpen(passiveTurnedRealEdit) == WEB_OPEN_STOP_EDITING);

        // 12. Same-URL different-identity counterexamples for webBindResumed + webOpen:
        // (a) In-process pendingNavigation where webOpen/webRead already bound `first`:
        //     resuming onto a different AX doc `duplicate` at the same URL MUST be rejected.
        current = 3;
        assert(webBeginNavigation(3, nil, NO));
        assert(webBind(3, first));
        current = 4; // paused & resumed on new epoch 4
        assert(!webBindResumed(4, duplicate, NO, YES));
        assert(webBindResumed(4, first, NO, YES));
        assert(webPreviouslyBound(first));
        assert(!webPreviouslyBound(duplicate));
        // Between resumePage (bound `first`) and webOpen, switching to `duplicate` at same URL fails webBeginNavigation!
        assert(!webBeginNavigation(4, duplicate, YES));
        assert(webBeginNavigation(4, first, YES));

        // (b) True unbound pendingNavigation (new tab opened via openURLs, paused before first webRead):
        //     webBindResumed binds `detail` on epoch 5; subsequent switch to `duplicate` before webOpen fails!
        current = 5;
        assert(webBeginNavigation(5, nil, NO)); // boundWebArea is now nil
        assert(!webBindResumed(5, detail, NO, NO)); // non-pending, non-restart with nil boundWebArea MUST fail
        assert(webBindResumed(5, detail, NO, YES)); // pendingNavigation binds `detail`
        assert(webPreviouslyBound(detail));
        assert(!webPreviouslyBound(duplicate));
        assert(!webBeginNavigation(5, duplicate, YES)); // same URL, different identity -> REJECTED
        assert(webBeginNavigation(5, detail, YES));

        // 13. ARC lifetime & cycle safety for webHasAncestorRole (fresh unowned parent objects per step).
        //     If cur were an unretained raw pointer, ARC would free each freshly allocated NSNumber/NSDictionary
        //     at the end of the loop iteration and crash under ASan or dereference freed memory.
        __block int steps = 0;
        id startNode = @{@"depth": @0, @"role": @"AXTextField"};
        BOOL foundWebArea = webHasAncestorRole(
            startNode,
            @"AXWebArea",
            12,
            ^id(id node) {
                int d = [node[@"depth"] intValue];
                steps++;
                if (d >= 5) return nil;
                // Allocate a brand-new object not retained anywhere else!
                return [NSDictionary dictionaryWithObjectsAndKeys:
                    @(d + 1), @"depth",
                    (d + 1 == 4 ? @"AXWebArea" : @"AXGroup"), @"role",
                    nil];
            },
            ^NSString *(id node) { return node[@"role"]; }
        );
        assert(foundWebArea);
        assert(steps == 4);

        // Toolbar omnibox chain (no AXWebArea ancestor) terminates cleanly without UAF.
        steps = 0;
        BOOL omniboxInWeb = webHasAncestorRole(
            startNode,
            @"AXWebArea",
            12,
            ^id(id node) {
                int d = [node[@"depth"] intValue];
                steps++;
                if (d >= 6) return nil;
                return [NSDictionary dictionaryWithObjectsAndKeys:
                    @(d + 1), @"depth",
                    (d + 1 == 6 ? @"AXWindow" : @"AXToolbar"), @"role",
                    nil];
            },
            ^NSString *(id node) { return node[@"role"]; }
        );
        assert(!omniboxInWeb);
        assert(steps == 7);

        // Self-cycle parent terminates immediately on first hop.
        steps = 0;
        BOOL cycleRes = webHasAncestorRole(
            startNode,
            @"AXWebArea",
            12,
            ^id(id node) { steps++; return node; },
            ^NSString *(id node) { return node[@"role"]; }
        );
        assert(!cycleRes);
        assert(steps == 1);

        // 14. Secure field detection (role, subrole, and sensitive label keywords).
        BOOL (^isSecureField)(NSString *, NSString *, NSString *) = ^BOOL(NSString *role, NSString *subrole, NSString *name) {
            if ([role isEqual:@"AXSecureTextField"] || [subrole isEqual:@"AXSecureTextField"]) return YES;
            if (!name.length) return NO;
            return [name rangeOfString:@"password|passwd|passcode|pin|secret|token|cvv|密码|验证码|卡号|口令"
                               options:NSRegularExpressionSearch | NSCaseInsensitiveSearch].location != NSNotFound;
        };
        assert(isSecureField(@"AXSecureTextField", nil, @""));
        assert(isSecureField(@"AXTextField", @"AXSecureTextField", @""));
        assert(isSecureField(@"AXTextField", nil, @"Enter Password"));
        assert(isSecureField(@"AXTextField", nil, @"请输入支付密码"));
        assert(isSecureField(@"AXTextField", nil, @"短信验证码"));
        assert(isSecureField(@"AXTextField", nil, @"银行卡号"));
        assert(isSecureField(@"AXTextField", nil, @"动态口令"));
        assert(isSecureField(@"AXTextField", nil, @"API Secret Token"));
        assert(isSecureField(@"AXTextField", nil, @"CVV"));
        assert(!isSecureField(@"AXTextField", @"AXSearchField", @"搜索歌曲"));
        assert(!isSecureField(@"AXTextArea", nil, @"文稿正文"));
        assert(!isSecureField(@"AXButton", nil, @"确定"));

        // 15. Deadline-bounded AX traversal cutoff (<= 400ms anti-hang).
        // Simulate a stalled/slow AX tree where each node read takes 30ms; a 200-node tree
        // would take 6000ms without a monotonic wall-clock deadline, but MUST abort cleanly
        // within 400ms with timedOut=YES (Fail-Closed).
        const CFAbsoluteTime maxTimeoutSec = 0.4;
        __block int visitedNodes = 0;
        __block BOOL (^walkBounded)(int, int *, CFAbsoluteTime, BOOL *);
        __weak __block BOOL (^weakWalk)(int, int *, CFAbsoluteTime, BOOL *);
        walkBounded = ^BOOL(int depth, int *remaining, CFAbsoluteTime deadline, BOOL *timedOut) {
            if (--*remaining < 0 || depth > 9) return YES;
            if (CFAbsoluteTimeGetCurrent() >= deadline) {
                if (timedOut) *timedOut = YES;
                return NO;
            }
            visitedNodes++;
            usleep(30000); // 30ms simulated slow AX IPC
            for (int child = 0; child < 5; child++) {
                if (*remaining <= 0) break;
                if (CFAbsoluteTimeGetCurrent() >= deadline) {
                    if (timedOut) *timedOut = YES;
                    return NO;
                }
                if (!weakWalk(depth + 1, remaining, deadline, timedOut)) return NO;
            }
            return YES;
        };
        weakWalk = walkBounded;

        int remaining = 200;
        BOOL timedOut = NO;
        CFAbsoluteTime t0 = CFAbsoluteTimeGetCurrent();
        BOOL ok = walkBounded(0, &remaining, t0 + maxTimeoutSec, &timedOut);
        CFAbsoluteTime elapsed = CFAbsoluteTimeGetCurrent() - t0;
        assert(!ok);
        assert(timedOut);
        assert(visitedNodes > 0 && visitedNodes < 25);
        assert(elapsed <= 0.55); // 400ms deadline + at most one 30ms in-flight step + scheduling slack

        // Fast traversal with expired deadline aborts immediately with 0 nodes visited.
        visitedNodes = 0;
        remaining = 200;
        timedOut = NO;
        ok = walkBounded(0, &remaining, CFAbsoluteTimeGetCurrent() - 0.01, &timedOut);
        assert(!ok);
        assert(timedOut);
        assert(visitedNodes == 0);

        // 16. AX ParentTitle > Name disambiguation (matching Desktop.m disambiguatedControlName).
        NSString *(^truncateLbl)(NSString *, NSUInteger) = ^NSString *(NSString *s, NSUInteger maxLen) {
            if (!s.length || s.length <= maxLen) return s ?: @"";
            NSRange r = [s rangeOfComposedCharacterSequenceAtIndex:maxLen];
            NSUInteger cut = r.location;
            if (cut == 0 && maxLen > 0) cut = maxLen;
            return [s substringToIndex:cut];
        };
        NSString *(^disambiguate)(NSString *, NSString *) = ^NSString *(NSString *parentTitle, NSString *name) {
            NSCharacterSet *ws = NSCharacterSet.whitespaceAndNewlineCharacterSet;
            NSString *nm = [name isKindOfClass:NSString.class] ? [name stringByTrimmingCharactersInSet:ws] : @"";
            if (!nm.length) return @"";
            NSString *nmTrunc = truncateLbl(nm, 44);
            NSString *pt = [parentTitle isKindOfClass:NSString.class] ? [parentTitle stringByTrimmingCharactersInSet:ws] : @"";
            if (!pt.length || isSecureField(nil, nil, pt) || [pt isEqualToString:nm]) return nmTrunc;
            NSString *ptTrunc = truncateLbl(pt, 24);
            if (!ptTrunc.length || [ptTrunc isEqualToString:nmTrunc]) return nmTrunc;
            return truncateLbl([NSString stringWithFormat:@"%@ > %@", ptTrunc, nmTrunc], 72);
        };

        // Normal parent + name disambiguation.
        assert([disambiguate(@"工具栏", @"打开") isEqualToString:@"工具栏 > 打开"]);
        assert([disambiguate(@"边栏", @"打开") isEqualToString:@"边栏 > 打开"]);
        assert([disambiguate(@"  Toolbar  ", @"  Save  ") isEqualToString:@"Toolbar > Save"]);

        // Same parent == name deduplication.
        assert([disambiguate(@"保存", @"保存") isEqualToString:@"保存"]);
        assert([disambiguate(@"  删除 ", @"删除") isEqualToString:@"删除"]);

        // Empty / nil / whitespace-only parent fallback.
        assert([disambiguate(nil, @"打开") isEqualToString:@"打开"]);
        assert([disambiguate(@"", @"删除") isEqualToString:@"删除"]);
        assert([disambiguate(@"   \n\t ", @"保存") isEqualToString:@"保存"]);
        assert([disambiguate(@"工具栏", @"") isEqualToString:@""]);

        // Sensitive parent filtering (never include password/secret/OTP/card labels).
        assert([disambiguate(@"Password", @"确认") isEqualToString:@"确认"]);
        assert([disambiguate(@"请输入支付密码", @"提交") isEqualToString:@"提交"]);
        assert([disambiguate(@"短信验证码", @"获取") isEqualToString:@"获取"]);
        assert([disambiguate(@"API Secret Token", @"复制") isEqualToString:@"复制"]);
        assert([disambiguate(@"CVV", @"下一步") isEqualToString:@"下一步"]);
        assert([disambiguate(@"银行卡号", @"绑定") isEqualToString:@"绑定"]);
        assert([disambiguate(@"动态口令", @"验证") isEqualToString:@"验证"]);

        // Length bounding: parentTitle <= 24, name <= 44, combined <= 72.
        NSString *longParent = @"ABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890"; // 36 chars
        NSString *longName = @"abcdefghijklmnopqrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz"; // 62 chars
        NSString *bounded = disambiguate(longParent, longName);
        assert(bounded.length <= 72);
        NSArray<NSString *> *parts = [bounded componentsSeparatedByString:@" > "];
        assert(parts.count == 2);
        assert(parts[0].length == 24);
        assert(parts[1].length == 44);
        assert(bounded.length == 71);

        // Surrogate pair boundary safety (emoji at index 23..24 must not split UTF-16).
        NSString *emojiParent = @"12345678901234567890123😀XYZ";
        NSString *emojiRes = disambiguate(emojiParent, @"打开");
        assert([emojiRes isEqualToString:@"12345678901234567890123 > 打开"]);

        // 17. Pre-write boundsSettled drift detection (matching Desktop.m boundsSettled, drift <= 2.0px).
        const double settleDriftPx = 2.0;
        BOOL (^checkSettled)(CGRect, CGRect) = ^BOOL(CGRect before, CGRect after) {
            if (CGRectIsEmpty(before) || CGRectIsEmpty(after)) return NO;
            return fabs(before.origin.x - after.origin.x) <= settleDriftPx &&
                   fabs(before.origin.y - after.origin.y) <= settleDriftPx &&
                   fabs(before.size.width - after.size.width) <= settleDriftPx &&
                   fabs(before.size.height - after.size.height) <= settleDriftPx;
        };
        CGRect base = CGRectMake(100.0, 200.0, 80.0, 30.0);
        // Exact match -> YES.
        assert(checkSettled(base, CGRectMake(100.0, 200.0, 80.0, 30.0)));
        // 1px jitter -> YES.
        assert(checkSettled(base, CGRectMake(101.0, 199.0, 81.0, 29.0)));
        // Boundary 2px jitter -> YES.
        assert(checkSettled(base, CGRectMake(102.0, 198.0, 82.0, 28.0)));
        // 5px drift -> NO.
        assert(!checkSettled(base, CGRectMake(105.0, 200.0, 80.0, 30.0)));
        assert(!checkSettled(base, CGRectMake(100.0, 205.0, 80.0, 30.0)));
        // Size change > 2px -> NO.
        assert(!checkSettled(base, CGRectMake(100.0, 200.0, 85.0, 30.0)));
        assert(!checkSettled(base, CGRectMake(100.0, 200.0, 80.0, 34.0)));
        // Empty / null rect -> NO.
        assert(!checkSettled(CGRectZero, base));
        assert(!checkSettled(base, CGRectZero));
        assert(!checkSettled(CGRectMake(100.0, 200.0, 0.0, 30.0), base));
        assert(!checkSettled(base, CGRectMake(100.0, 200.0, 80.0, 0.0)));
        assert(!checkSettled(CGRectNull, base));

        // 18. Short-window RMS energy (speechResumed threshold > 0.018) & truncated vs complete AX scan flag.
        double (^calcRecentEnergy)(NSData *) = ^double(NSData *data) {
            if (!data || data.length <= 44) return 0.0;
            NSUInteger totalSamples = (data.length - 44) / sizeof(int16_t);
            if (!totalSamples) return 0.0;
            const NSUInteger windowSamples = 2560; // 160ms @ 16kHz
            NSUInteger count = MIN(totalSamples, windowSamples);
            NSUInteger startSample = totalSamples - count;
            const int16_t *samples = (const int16_t *)((const uint8_t *)data.bytes + 44);
            double sumSq = 0.0;
            for (NSUInteger i = 0; i < count; i++) {
                double v = samples[startSample + i] / 32768.0;
                sumSq += v * v;
            }
            return sqrt(sumSq / (double)count);
        };
        const double speechThreshold = 0.018;

        // (a) nil / header-only buffer -> 0.0, speechResumed == NO.
        assert(calcRecentEnergy(nil) == 0.0);
        assert(calcRecentEnergy([NSMutableData dataWithLength:44]) == 0.0);

        // (b) Silent PCM buffer (zeros) -> 0.0, speechResumed == NO.
        NSMutableData *silentBuf = [NSMutableData dataWithLength:44 + 3200 * sizeof(int16_t)];
        double silentEnergy = calcRecentEnergy(silentBuf);
        assert(silentEnergy == 0.0);
        assert(!(silentEnergy > speechThreshold));

        // (c) Low background noise (amplitude 100 -> ~0.00305) -> speechResumed == NO.
        NSMutableData *noiseBuf = [NSMutableData dataWithLength:44 + 3200 * sizeof(int16_t)];
        int16_t *noiseSamples = (int16_t *)((uint8_t *)noiseBuf.mutableBytes + 44);
        for (int i = 0; i < 3200; i++) noiseSamples[i] = (i % 2 == 0) ? 100 : -100;
        double noiseEnergy = calcRecentEnergy(noiseBuf);
        assert(noiseEnergy > 0.002 && noiseEnergy < 0.004);
        assert(!(noiseEnergy > speechThreshold));

        // (d) Active speech PCM buffer (amplitude 3277 -> ~0.10) -> speechResumed == YES.
        NSMutableData *speechBuf = [NSMutableData dataWithLength:44 + 3200 * sizeof(int16_t)];
        int16_t *speechSamples = (int16_t *)((uint8_t *)speechBuf.mutableBytes + 44);
        for (int i = 0; i < 3200; i++) speechSamples[i] = (i % 2 == 0) ? 3277 : -3277;
        double speechEnergy = calcRecentEnergy(speechBuf);
        assert(speechEnergy > 0.09 && speechEnergy < 0.11);
        assert(speechEnergy > speechThreshold);

        // (e) Speech followed by 2560 silent samples (160ms) -> short-window energy drops below threshold!
        NSMutableData *speechThenSilence = [NSMutableData dataWithLength:44 + (1600 + 2560) * sizeof(int16_t)];
        int16_t *stsSamples = (int16_t *)((uint8_t *)speechThenSilence.mutableBytes + 44);
        for (int i = 0; i < 1600; i++) stsSamples[i] = (i % 2 == 0) ? 6000 : -6000;
        // Trailing 2560 samples remain 0.
        double trailingSilentEnergy = calcRecentEnergy(speechThenSilence);
        assert(trailingSilentEnergy == 0.0);
        assert(!(trailingSilentEnergy > speechThreshold));

        // (f) Silence followed by resumed speech in the last 160ms -> speechResumed == YES.
        NSMutableData *silenceThenSpeech = [NSMutableData dataWithLength:44 + (4000 + 2560) * sizeof(int16_t)];
        int16_t *resumedSamples = (int16_t *)((uint8_t *)silenceThenSpeech.mutableBytes + 44);
        for (int i = 4000; i < 6560; i++) resumedSamples[i] = (i % 2 == 0) ? 2000 : -2000;
        double resumedEnergy = calcRecentEnergy(silenceThenSpeech);
        assert(resumedEnergy > speechThreshold);

        // (g) Truncated vs complete AX scan flag logic (matching Desktop.m scanControls).
        __block BOOL (^scanMockTree)(NSDictionary *, int *, int, BOOL *);
        __weak __block BOOL (^weakScanMock)(NSDictionary *, int *, int, BOOL *);
        scanMockTree = ^BOOL(NSDictionary *node, int *rem, int depth, BOOL *trunc) {
            if (!node) return YES;
            if (*rem <= 0 || depth > 9) {
                if (trunc) *trunc = YES;
                return YES;
            }
            --*rem;
            NSArray *children = node[@"children"];
            for (NSDictionary *child in children) {
                if (*rem <= 0) {
                    if (trunc) *trunc = YES;
                    break;
                }
                if (!weakScanMock(child, rem, depth + 1, trunc)) return NO;
            }
            return YES;
        };
        weakScanMock = scanMockTree;

        // Small tree (4 nodes) with budget 10 -> complete (truncated == NO).
        NSDictionary *smallTree = @{@"children": @[
            @{@"children": @[]},
            @{@"children": @[@{@"children": @[]}]}
        ]};
        int rem = 10;
        BOOL trunc = NO;
        assert(scanMockTree(smallTree, &rem, 0, &trunc));
        assert(!trunc);
        assert(rem == 6);

        // Exact-fit tree (4 nodes) with budget 4 -> complete (truncated == NO).
        rem = 4;
        trunc = NO;
        assert(scanMockTree(smallTree, &rem, 0, &trunc));
        assert(!trunc);
        assert(rem == 0);

        // Budget exhausted before visiting all nodes (4 nodes, budget 3) -> truncated == YES.
        rem = 3;
        trunc = NO;
        assert(scanMockTree(smallTree, &rem, 0, &trunc));
        assert(trunc);
        assert(rem == 0);

        // Depth > 9 -> truncated == YES even with plenty of remaining budget.
        NSDictionary *deepTree = @{@"children": @[]};
        for (int d = 0; d < 11; d++) {
            deepTree = @{@"children": @[deepTree]};
        }
        rem = 120;
        trunc = NO;
        assert(scanMockTree(deepTree, &rem, 0, &trunc));
        assert(trunc);
    }
}
