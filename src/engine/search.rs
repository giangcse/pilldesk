//! Tìm nhanh không dấu: "bao cao" khớp "Báo cáo tháng 11.xlsx".

use unicode_normalization::UnicodeNormalization;

use crate::model::Model;

/// Bỏ dấu tiếng Việt (và dấu Latin nói chung), đổi đ -> d, chữ thường.
pub fn fold(s: &str) -> String {
    s.nfd()
        .filter(|c| !('\u{300}'..='\u{36F}').contains(c))
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'đ' { 'd' } else { c })
        .collect()
}

/// Một kết quả: vị trí trong `Model::searchable()` + điểm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub index: usize,
    pub score: i32,
}

/// Điểm khớp của tên (đã fold) với các từ của truy vấn (đã fold). `None` = không khớp.
/// Mọi từ phải có mặt; đầu tên / đầu từ được cộng điểm; tên ngắn được ưu tiên.
pub fn score(name: &str, words: &[String]) -> Option<i32> {
    let mut total = 0;
    for w in words {
        let pos = name.find(w.as_str())?;
        total += 10;
        if pos == 0 {
            total += 30;
        } else if name[..pos].ends_with([' ', '_', '-', '.', '(']) {
            total += 15;
        }
    }
    Some(total - (name.chars().count() as i32 / 8))
}

pub fn search(model: &Model, query: &str, limit: usize) -> Vec<Hit> {
    let words: Vec<String> = fold(query).split_whitespace().map(str::to_owned).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<Hit> = model
        .searchable()
        .enumerate()
        .filter_map(|(index, (item, _))| score(&fold(&item.name), &words).map(|score| Hit { index, score }))
        .collect();
    hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.index.cmp(&b.index)));
    hits.truncate(limit);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_vietnamese() {
        assert_eq!(fold("Báo cáo ĐẦU TƯ Hạ tầng"), "bao cao dau tu ha tang");
        // Dạng NFD (dấu rời) cũng bỏ dấu đúng.
        let nfd: String = "Hồ sơ".nfd().collect();
        assert_eq!(fold(&nfd), "ho so");
    }

    #[test]
    fn scoring() {
        let w = |q: &str| fold(q).split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        let name = fold("Báo cáo tổng hợp tháng 11.xlsx");
        assert!(score(&name, &w("bao cao")).is_some());
        assert!(score(&name, &w("tong 11")).is_some());
        assert!(score(&name, &w("bao gia")).is_none());
        // Khớp đầu tên điểm cao hơn khớp giữa tên.
        let a = score(&fold("Báo giá VNPT"), &w("bao")).unwrap();
        let b = score(&fold("Quy trình phê duyệt báo giá"), &w("bao")).unwrap();
        assert!(a > b);
    }
}
