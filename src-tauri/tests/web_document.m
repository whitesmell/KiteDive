// Run without browser access. Distinct objects model two AXWebAreas at one URL.
#import <AppKit/AppKit.h>
#include <assert.h>
static uint64_t current=1;
static bool od_live(uint64_t epoch){ return epoch==current; }
#include "../native/WebDocument.inc"

int main(void) {
    @autoreleasepool {
        id first=[NSObject new], duplicate=[NSObject new], detail=[NSObject new];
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
    }
}
