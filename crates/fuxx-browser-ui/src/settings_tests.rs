use super::*;

fn entry(key: &str, value: &str) -> Entry {
    Entry {
        key: key.into(),
        value: value.into(),
    }
}

/// `open_links_in`, as read.
fn read_open_links_in(entries: &[Entry]) -> (OpenLinksIn, Vec<String>) {
    let (read, warnings) = BrowserSettings::from_entries(entries);
    (read.open_links_in, warnings)
}

/// `address_bar`, as read.
fn read_address_bar(entries: &[Entry]) -> (bool, Vec<String>) {
    let (read, warnings) = BrowserSettings::from_entries(entries);
    (read.address_bar, warnings)
}

/// `keep_data`, as read.
fn read_keep_data(entries: &[Entry]) -> (bool, Vec<String>) {
    let (read, warnings) = BrowserSettings::from_entries(entries);
    (read.keep_data, warnings)
}

#[test]
fn open_links_in_defaults_to_a_split_and_reads_its_three_values() {
    let links = |v: &str| read_open_links_in(&[entry("open-links-in", v)]);
    assert_eq!(read_open_links_in(&[]), (OpenLinksIn::Split, vec![]));
    assert_eq!(links("split").0, OpenLinksIn::Split);
    assert_eq!(links("Tab").0, OpenLinksIn::ThisPane);
    assert_eq!(links("browser").0, OpenLinksIn::Browser);
    assert_eq!(
        links("window"),
        (
            OpenLinksIn::Split,
            vec!["open-links-in \"window\": expected split, tab or browser".to_string()]
        )
    );
    assert_eq!(
        OpenLinksIn::ALL.map(OpenLinksIn::label),
        ["Split on the right", "Tab in this pane", "Default browser"]
    );
}

#[test]
fn browser_address_bar_setting_defaults_on_and_warns_on_junk() {
    let bar = |v: &str| entry("browser-address-bar", v);
    assert_eq!(read_address_bar(&[]), (true, vec![]));
    assert_eq!(read_address_bar(&[bar(" OFF ")]), (false, vec![]));
    assert_eq!(read_address_bar(&[bar("off"), bar("On")]), (true, vec![]));
    let (on, warnings) = read_address_bar(&[bar("off"), bar("hidden")]);
    assert!(!on); // the bad value leaves the previous one in place
    assert_eq!(
        warnings,
        vec!["browser-address-bar \"hidden\": expected on or off".to_string()]
    );
    // An empty value resets to the default (on).
    assert_eq!(read_address_bar(&[bar("off"), bar("")]), (true, vec![]));
    // Other keys are ignored.
    assert_eq!(
        read_address_bar(&[entry("browser-keep-data", "off")]),
        (true, vec![])
    );
}

#[test]
fn browser_keep_data_setting_defaults_off_and_warns_on_junk() {
    let keep = |v: &str| entry("browser-keep-data", v);
    assert_eq!(read_keep_data(&[]), (false, vec![]));
    assert_eq!(read_keep_data(&[keep(" ON ")]), (true, vec![]));
    assert_eq!(read_keep_data(&[keep("on"), keep("Off")]), (false, vec![]));
    let (on, warnings) = read_keep_data(&[keep("on"), keep("forever")]);
    assert!(on); // the bad value leaves the previous one in place
    assert_eq!(
        warnings,
        vec!["browser-keep-data \"forever\": expected on or off".to_string()]
    );
    // An empty value resets to the default (off).
    assert_eq!(read_keep_data(&[keep("on"), keep("")]), (false, vec![]));
    // Other keys are ignored.
    assert_eq!(
        read_keep_data(&[entry("browser-address-bar", "on")]),
        (false, vec![])
    );
}

#[test]
fn agent_tabs_get_the_browser_tools_unless_switched_off() {
    let tools = |entries: &[Entry]| BrowserSettings::from_entries(entries).0.agent_tools;
    assert!(tools(&[]));
    assert!(!tools(&[entry("browser-tools", "off")]));
}

#[test]
fn the_engine_is_unasked_until_it_is_chosen() {
    let engine = |entries: &[Entry]| {
        let (read, warnings) = BrowserSettings::from_entries(entries);
        (read.engine, warnings)
    };
    let of = |v: &str| engine(&[entry("browser-engine", v)]);
    assert_eq!(engine(&[]), (None, vec![]), "never asked");
    assert_eq!(of("webkit"), (Some(EngineChoice::WebKit), vec![]));
    assert_eq!(of(" Chromium "), (Some(EngineChoice::Chromium), vec![]));
    let (read, warnings) = of("gecko");
    assert_eq!(read, None);
    assert_eq!(
        warnings,
        ["browser-engine \"gecko\": expected webkit or chromium"]
    );
    // WebKit is written too: no line is never asked.
    assert_eq!(ENGINE.lines(0), ["webkit"]);
    assert_eq!(ENGINE.lines(1), ["chromium"]);
}

#[test]
fn which_chrome_is_a_path() {
    let app = |v: &str| {
        let entries = [entry("browser-chromium-app", v)];
        BrowserSettings::from_entries(&entries).0.browser
    };
    let edge = "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge";
    assert_eq!(app(edge), Some(edge.into()));
    assert_eq!(app(""), None);
    assert_eq!(BrowserSettings::from_entries(&[]).0.browser, None);
}
