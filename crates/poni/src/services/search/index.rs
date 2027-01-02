#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    App,
    Setting,
    File,
    ThisPc,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub kind: Kind,
    /// A .lnk file or an `ms-settings:` address, for Explorer to open.
    pub target: String,
}

// File results arrive asynchronously. Follow the selected target if rows move.
pub fn selection(hits: &[Entry], selected: &mut Option<(Kind, String)>, moves: i32) -> Option<usize> {
    let current = selected.as_ref().map_or(Some(0), |(kind, target)| {
        hits.iter().position(|e| e.kind == *kind && e.target == *target)
    });
    if hits.is_empty() { return None; }
    // Do not fall back to another target on a later repaint. Wait for navigation or a new query.
    let i = match current {
        Some(i) => (i as i32 + moves).clamp(0, hits.len() as i32 - 1) as usize,
        None if moves > 0 => 0,
        None if moves < 0 => hits.len() - 1,
        None => return None,
    };
    if moves != 0 {
        *selected = Some((hits[i].kind, hits[i].target.clone()));
    }
    Some(i)
}

fn app_term(q: &str) -> &str {
    q.strip_suffix(".exe").or_else(|| q.strip_suffix(".lnk")).filter(|s| !s.is_empty()).unwrap_or(q)
}

// Preserve punctuation and non-Latin names. Only display names are folded, never launch targets.
pub(crate) fn key(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        out.push(match c {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'â' | 'ă' | 'ấ'..='ặ' => 'a',
            'đ' => 'd',
            'è' | 'é' | 'ê' | 'ẹ'..='ệ' => 'e',
            'ì' | 'í' | 'ĩ' | 'ỉ' | 'ị' => 'i',
            'ò' | 'ó' | 'ô' | 'õ' | 'ơ' | 'ọ'..='ợ' => 'o',
            'ù' | 'ú' | 'ũ' | 'ư' | 'ụ'..='ự' => 'u',
            'ý' | 'ỳ'..='ỹ' => 'y',
            '\u{300}'..='\u{303}' | '\u{306}' | '\u{309}' | '\u{31b}' | '\u{323}' => continue,
            c => c,
        });
    }
    out
}

#[derive(PartialEq)]
pub struct Index(Vec<(String, Entry)>);

impl Index {
    pub const fn new() -> Self { Self(Vec::new()) }

    pub fn is_empty(&self) -> bool { self.0.is_empty() }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.0.iter().map(|(_, entry)| entry)
    }

    pub fn apps(links: &[Entry], installed: Vec<Entry>) -> Self {
        let mut apps = links.to_vec();
        apps.extend(installed);
        // A shortcut wins over a Shell alias. Accented names may be distinct apps.
        apps.sort_by_cached_key(|e| e.name.to_lowercase());
        apps.dedup_by(|a, b| a.name.to_lowercase() == b.name.to_lowercase());
        Self(apps.into_iter().map(|e| (key(&e.name), e)).collect())
    }

    pub fn push(&mut self, entry: Entry) {
        self.0.push((key(&entry.name), entry));
    }

    pub fn matches(&self, text: &str, apps_only: bool, limit: usize) -> Vec<Entry> {
        let q = key(text);
        if q.is_empty() {
            if !text.is_empty() { return Vec::new(); }
            return self.entries().filter(|e| e.kind == Kind::App).take(limit).cloned().collect();
        }
        let app = app_term(&q);
        let mut hits = Vec::new();
        for (name, entry) in &self.0 {
            if apps_only && entry.kind != Kind::App { continue; }
            let term = if entry.kind == Kind::App { app } else { &q };
            let rank = if name == term { 0 }
                else if name.starts_with(term) { 1 }
                else if name.split_whitespace().any(|w| w.starts_with(term)) { 2 }
                else if name.contains(term) { 3 }
                else { continue };
            hits.push((rank, name.len(), entry));
        }
        hits.sort_by_key(|&(rank, len, _)| (rank, len));
        hits.into_iter().take(limit).map(|(_, _, e)| e.clone()).collect()
    }
}

pub struct FileSearch {
    pub pending: Option<String>,
    pub completed: String,
    pub results: Vec<Entry>,
    pub working: bool,
}

impl FileSearch {
    pub const fn new() -> Self {
        Self { pending: None, completed: String::new(), results: Vec::new(), working: false }
    }

    // Called on edits and reopen only. Even an identical query may now have different files.
    pub fn request(&mut self, text: String) -> bool {
        self.completed.clear();
        self.results.clear();
        let valid = text.chars().nth(1).is_some() && !std::path::Path::new(&text).is_absolute();
        self.pending = if valid { Some(text) } else if self.working { Some(String::new()) } else { None };
        if self.working || !valid { return false; }
        self.working = true;
        true
    }

    pub fn finish(&mut self, request: Option<String>, results: Vec<Entry>) -> bool {
        if self.pending.is_some() { return false; }
        self.completed = request.unwrap_or_default();
        self.results = results;
        self.working = false;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> Entry {
        Entry { name: name.into(), target: format!("{name}.lnk"), kind: Kind::App }
    }

    #[test]
    fn refresh_replaces_removed_apps_and_prefers_shortcuts() {
        let mut shell = app("Editor");
        shell.target = "shell:AppsFolder\\Editor".into();
        let before = Index::apps(&[app("Editor")], vec![shell, app("Old")]);
        assert_eq!(before.matches("", true, 10), [app("Editor"), app("Old")]);
        let after = Index::apps(&[app("Editor")], vec![app("New")]);
        assert_eq!(after.matches("", true, 10), [app("Editor"), app("New")]);
    }

    #[test]
    fn vietnamese_names_rank_without_changing_targets() {
        let mut index = Index::apps(&[], vec![app("Bản Đồ"), app("Đồ họa"), app("Đồ"), app("C++"), app("東京")]);
        index.push(Entry { name: "Đổi".into(), target: "ms-settings:".into(), kind: Kind::Setting });
        assert_eq!(index.matches("DO.exe", true, 5), [app("Đồ"), app("Đồ họa"), app("Bản Đồ")]);
        assert_eq!(index.matches("Đo\u{302}\u{300}", false, 1), [app("Đồ")]);
        assert_eq!(index.matches("doi", false, 2)[0].kind, Kind::Setting);
        assert!(index.matches("doi", true, 2).is_empty());
        assert_eq!(index.matches("c++", true, 1), [app("C++")]);
        assert_eq!(index.matches("東京", true, 1), [app("東京")]);
        assert_eq!(key("ĐẶNG THỊ THÙY DƯƠNG"), "dang thi thuy duong");
    }

    #[test]
    fn arrows_follow_the_selected_app_and_never_submit_a_replacement() {
        let mut hits = ["Editor", "Excel"].map(|name| Entry {
            name: name.into(), kind: Kind::App, target: format!("{name}.lnk"),
        });
        let mut selected = None;
        assert_eq!(selection(&hits, &mut selected, -1), Some(0));
        assert_eq!(selection(&hits, &mut selected, 1), Some(1));
        assert_eq!(selection(&hits, &mut selected, 1), Some(1));
        hits.reverse();
        assert_eq!(selection(&hits, &mut selected, 0), Some(0));
        assert_eq!(selection(&hits[1..], &mut selected, 0), None);
        assert_eq!(selection(&hits[1..], &mut selected, 0), None);
        assert_eq!(selection(&[], &mut selected, 1), None);
        assert_eq!(selection(&hits, &mut selected, 0), Some(0));
        assert_eq!(selection(&hits[1..], &mut selected, 1), Some(0));
        assert_eq!(selected, Some((Kind::App, "Editor.lnk".into())));
    }

    #[test]
    fn repeat_query_reloads_and_discards_late_results() {
        let mut state = FileSearch::new();
        assert!(state.request("ab".into()));
        let first = state.pending.take();
        assert!(state.finish(first, vec![app("old")]));
        assert!(state.request("ab".into()));
        assert!(state.results.is_empty());
        let second = state.pending.take();
        assert!(!state.request("a".into()));
        assert!(!state.request("ab".into()));
        assert!(!state.finish(second, vec![app("stale")]));
        let last = state.pending.take();
        assert!(state.finish(last, vec![app("new")]));
        assert_eq!(state.results, [app("new")]);
        assert!(!state.request(String::new()));
        assert!(!state.working && state.results.is_empty());
    }
}
