use super::*;

/// A plan card's title (the 2026-11-25 chores): its first `#` heading, less a leading
/// "Plan:", else "Plan".
#[test]
fn plan_title_falls_back() {
    assert_eq!(plan_title("# Plan: Retry\n\n## Steps"), "Retry");
    assert_eq!(plan_title("# Retry"), "Retry");
    assert_eq!(plan_title("intro\n# Later"), "Later");
    assert_eq!(plan_title("no heading"), "Plan");
    assert_eq!(plan_title(""), "Plan");
    assert_eq!(plan_title("## Only a second level"), "Plan");
}

/// A provider that overrides nothing it needn't.
struct Plain;
struct Silent;
static PLAIN_INFO: ProviderInfo = ProviderInfo {
    name: "plain",
    label: "Plain",
    badge: "PL",
    who: ("P", "plain"),
    badge_rgb: 0,
    logo: None,
    interrupts: false,
    modes: &[],
    default_mode: None,
};
impl Translator for Silent {
    fn hello(&mut self) -> Vec<String> {
        Vec::new()
    }
    fn decode(&mut self, _line: &str) -> Vec<Event> {
        Vec::new()
    }
    fn encode(&mut self, _action: &Action) -> Vec<String> {
        Vec::new()
    }
}
impl Provider for Plain {
    fn info(&self) -> &'static ProviderInfo {
        &PLAIN_INFO
    }
    fn argv(&self, _start: &Start) -> Vec<String> {
        Vec::new()
    }
    fn classic_argv(&self, _conversation: &str) -> Vec<String> {
        Vec::new()
    }
    fn program(&self) -> &'static str {
        "plain"
    }
    fn translator(&self) -> Box<dyn Translator> {
        Box::new(Silent)
    }
}

#[test]
fn a_provider_takes_images_up_to_5_mb_raw_unless_it_says_otherwise() {
    assert_eq!(Plain.image_limit(), ImageLimit::Raw(5 * 1024 * 1024));
}

#[test]
fn an_encoded_limit_is_checked_on_the_base64_size() {
    let five = 5 * 1024 * 1024;
    let encoded = ImageLimit::Encoded(five);
    assert_eq!(encoded.raw_max(), 3_932_160);
    assert_eq!(base64(&vec![0; encoded.raw_max()]).len(), five);
    assert!(encoded.fits(3_932_160));
    assert!(!encoded.fits(3_932_161), "4 more digits: over 5 MB");
    assert_eq!(
        encoded.refusal("Claude", "a.png"),
        "Image too big for Claude (3.75 MB max): a.png"
    );
    let raw = ImageLimit::Raw(five);
    assert_eq!(raw.raw_max(), five);
    assert!(raw.fits(five) && !raw.fits(five + 1));
    assert_eq!(raw.refusal("agy", "a.png"), "Image over 5 MB: a.png");
}

#[test]
fn a_conversation_is_named_by_the_providers_id_shape() {
    let args = "agent --id abc --id 6a1c234d-7469-40ef-b093-c74ad8006c28";
    assert_eq!(
        conversation_after(args, &["--id"], uuid_shaped).as_deref(),
        Some("6a1c234d-7469-40ef-b093-c74ad8006c28")
    );
    assert_eq!(
        conversation_after(args, &["--id"], |w| w == "abc").as_deref(),
        Some("abc")
    );
    assert_eq!(conversation_after(args, &["--other"], uuid_shaped), None);
}

#[test]
fn a_new_id_is_a_random_v4_uuid() {
    let a = new_uuid().expect("16 random bytes");
    let b = new_uuid().expect("16 random bytes");
    assert!(uuid_shaped(&a), "{a}");
    assert_ne!(a, b);
    assert_eq!(&a[14..15], "4", "version 4: {a}");
    assert!("89ab".contains(&a[19..20]), "the RFC 4122 variant: {a}");
    assert_eq!(a, a.to_lowercase());
}

/// A provider that says nothing of its ids: no id is chosen for it, and none of its ids is
/// typed into a shell (fail closed).
#[test]
fn a_provider_s_ids_are_its_own_unless_it_says() {
    assert_eq!(Plain.fresh_conversation_id(), None);
    assert!(!Plain.is_conversation_id("6a1c234d-7469-40ef-b093-c74ad8006c28"));
}

#[test]
fn a_model_is_labelled_as_it_is_unless_the_provider_knows_better() {
    assert_eq!(Plain.model_label("claude-opus-5-5"), "claude-opus-5-5");
    assert_eq!(Plain.model_label("gemini-3"), "gemini-3");
}

/// Batch 3, chore 2: a provider that says nothing can't branch, mints no message ids, sets
/// no environment and has no one-off file rewind.
/// Batch 3, wave 3: only a provider that says so can take back a message it hasn't read.
#[test]
fn a_provider_cant_cancel_a_queued_message_unless_it_says() {
    assert!(!Plain.cancels_queued());
    assert!(!agy::AGY.cancels_queued());
    assert!(claude::CLAUDE.cancels_queued());
}

#[test]
fn a_provider_cant_branch_unless_it_says() {
    assert_eq!(Plain.branching(), Branching::default());
    assert!(!Plain.branching().any());
    assert_eq!(Plain.fresh_message_id(), None);
    assert!(Plain.process_env(true).is_empty());
    let start = Start {
        tools: None,
        env: Vec::new(),
        cwd: PathBuf::from("/tmp"),
        resume: Some("x".into()),
        new_id: None,
        mode: None,
        model: None,
        effort: None,
        extra_args: Vec::new(),
        branch: None,
    };
    assert!(Plain.branch_point(Path::new("/tmp"), &start, "m").is_err());
    assert!(Plain.rewind_files_probe(&start, "m").is_none());
    assert_eq!(Plain.edit_tip(), None);
}

#[test]
fn by_name_finds_the_agents_and_nothing_else() {
    assert_eq!(by_name("claude").map(|p| p.info().name), Some("claude"));
    assert_eq!(by_name("agy").map(|p| p.info().label), Some("Antigravity"));
    assert_eq!(
        by_name("opencode").map(|p| p.catalog_key()),
        Some("opencode+native".into())
    );
    assert!(by_name("aider").is_none());
}
