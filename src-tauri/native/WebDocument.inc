// webOpen runs on the main thread, webRead on a worker. Keep one local
// accessibility reference per navigation. Never send it to the gateway.
static id boundWebArea;
static uint64_t boundWebEpoch;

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
