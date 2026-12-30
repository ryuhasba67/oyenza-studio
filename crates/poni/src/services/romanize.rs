//! Pronunciation lines for Korean and Chinese lyrics.

use poni_core::lrc::Lyrics;
use poni_core::romanize::{self, Ruby, Script};

/// Chinese runs longer than this are cut so a piece always fits the column.
const HAN_PIECE_MAX: usize = 8;

pub fn pronounce(lyrics: &Lyrics) -> Vec<Vec<Ruby>> {
    let texts: Vec<&str> = lyrics.lines.iter().map(|l| l.text.trim()).collect();
    match romanize::song_script(&texts) {
        None => Vec::new(),
        Some(Script::Korean) => each_line(&texts, romanize::korean_ruby),
        Some(Script::Chinese) => each_line(&texts, |t| split_long(romanize::chinese_ruby(t))),
    }
}

/// `read` for every line that needs a reading.
fn each_line(texts: &[&str], mut read: impl FnMut(&str) -> Vec<Ruby>) -> Vec<Vec<Ruby>> {
    texts.iter().map(|t| if romanize::needs_roman(t) { read(t) } else { Vec::new() }).collect()
}

/// Long runs of Chinese characters cut into pieces of `HAN_PIECE_MAX`, each
/// keeping its own syllables (one per character).
fn split_long(pieces: Vec<Ruby>) -> Vec<Ruby> {
    let mut out = Vec::with_capacity(pieces.len());
    for p in pieces {
        let chars: Vec<char> = p.text.chars().collect();
        let syllables: Vec<&str> = p.roman.split(' ').filter(|s| !s.is_empty()).collect();
        if chars.len() <= HAN_PIECE_MAX || syllables.len() != chars.len() {
            out.push(p);
            continue;
        }
        for (cs, ss) in chars.chunks(HAN_PIECE_MAX).zip(syllables.chunks(HAN_PIECE_MAX)) {
            out.push(Ruby { text: cs.iter().collect(), roman: ss.join(" ") });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_han_runs_split_with_their_syllables() {
        let p = Ruby { text: "一二三四五六七八九十".into(), roman: "yī èr sān sì wǔ liù qī bā jiǔ shí".into() };
        let out = split_long(vec![p]);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].text, "一二三四五六七八");
        assert_eq!(out[1].roman, "jiǔ shí");
    }
}
