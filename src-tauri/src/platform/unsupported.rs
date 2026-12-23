//! Features this platform does not have yet. The frontend hides their entry
//! points, so these messages only show if a call slips through.

pub mod screenshot {
    use crate::screenshot::ScreenCapture;

    pub fn capture() -> Result<ScreenCapture, String> {
        Err("当前系统暂不支持截图翻译。".into())
    }
}

pub mod ocr {
    use crate::ocr::{OcrLineBox, Recognizer};

    pub struct Engine;

    impl Recognizer for Engine {
        fn recognize(&self, _: &[u8], _: i32, _: i32) -> Result<Vec<OcrLineBox>, String> {
            Err("当前系统暂不支持文字识别。".into())
        }

        fn available_languages(&self) -> Result<Vec<String>, String> {
            Ok(Vec::new())
        }
    }
}

pub mod speech {
    pub fn speak_with_lang(_text: &str, _lang: &str) -> Result<(), String> {
        Err("当前系统暂不支持朗读。".into())
    }

    pub fn stop() {}
}
