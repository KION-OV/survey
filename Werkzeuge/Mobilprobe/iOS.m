// Isolated UI test. The installed HTML is the byte-for-byte distribution file.
#import <UIKit/UIKit.h>
#import <WebKit/WebKit.h>

@interface LocalProbe : UIResponder<UIApplicationDelegate, WKNavigationDelegate>
@property(nonatomic,strong) UIWindow *window;
@property(nonatomic,strong) WKWebView *web;
@property(nonatomic,copy) NSString *phase;
@property(nonatomic) BOOL done;
@property(nonatomic) BOOL started;
@end

@implementation LocalProbe
- (void)finish:(NSString *)json {
    if (self.done) return;
    self.done = YES;
    NSURL *documents = [NSFileManager.defaultManager URLsForDirectory:NSDocumentDirectory
                                                            inDomains:NSUserDomainMask].firstObject;
    NSURL *dest = [documents URLByAppendingPathComponent:[self.phase stringByAppendingString:@".json"]];
    [json writeToURL:dest atomically:YES encoding:NSUTF8StringEncoding error:nil];
}

- (void)fail:(NSString *)message {
    NSData *report = [NSJSONSerialization dataWithJSONObject:@{@"ok":@NO,@"error":message}
                                                   options:0 error:nil];
    [self finish:[[NSString alloc] initWithData:report encoding:NSUTF8StringEncoding]];
}

- (void)readResult {
    if (self.done) return;
    [self.web evaluateJavaScript:@"window.surveyTestResult || ''" completionHandler:^(id value, NSError *error) {
        if (error) [self fail:error.localizedDescription];
        else if ([value isKindOfClass:NSString.class] && [value length]) [self finish:value];
        else [self performSelector:@selector(readResult) withObject:nil afterDelay:0.25];
    }];
}

- (void)webView:(WKWebView *)web didFinishNavigation:(WKNavigation *)navigation {
    if (self.started) return;
    self.started = YES;
    NSString *test = [NSString stringWithContentsOfURL:[NSBundle.mainBundle URLForResource:@"Bedienung" withExtension:@"js"]
                                              encoding:NSUTF8StringEncoding error:nil];
    if (!test) { [self fail:@"Testscript missing"]; return; }
    NSString *body = [test stringByReplacingOccurrencesOfString:@"TEST_PHASE" withString:self.phase];
    [web evaluateJavaScript:[body stringByAppendingString:@"\n;true"] completionHandler:^(id value, NSError *error){
        if (error) [self fail:error.localizedDescription];
        else [self readResult];
    }];
}

- (void)webView:(WKWebView *)web didFailNavigation:(WKNavigation *)navigation withError:(NSError *)error {
    [self fail:error.localizedDescription];
}
- (void)webView:(WKWebView *)web didFailProvisionalNavigation:(WKNavigation *)navigation withError:(NSError *)error {
    [self fail:error.localizedDescription];
}
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)web {
    [self fail:@"Web content process terminated"];
}

- (BOOL)application:(UIApplication *)application didFinishLaunchingWithOptions:(NSDictionary *)options {
    self.phase = [NSProcessInfo.processInfo.arguments containsObject:@"reopen"] ? @"reopen" : @"initial";
    self.window = [[UIWindow alloc] initWithFrame:UIScreen.mainScreen.bounds];
    UIViewController *container = [UIViewController new];
    self.window.rootViewController = container;
    WKWebViewConfiguration *config = [WKWebViewConfiguration new];
    self.web = [[WKWebView alloc] initWithFrame:self.window.bounds configuration:config];
    self.web.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    self.web.navigationDelegate = self;
    [container.view addSubview:self.web];
    [self.window makeKeyAndVisible];
    NSURL *page = [NSBundle.mainBundle URLForResource:@"Aufmass" withExtension:@"html"];
    [self.web loadFileURL:page allowingReadAccessToURL:page];
    return YES;
}
@end

int main(int argc, char **argv){
    @autoreleasepool {
        return UIApplicationMain(argc, argv, nil, NSStringFromClass(LocalProbe.class));
    }
}
