//! The things and animals photos are tagged with: one fixed list, so local models and providers
//! tag alike and search finds tags in English and French.

/// `(label, English, French)`.
pub const TAGS: &[(&str, &str, &str)] = &[
    ("dog", "dog", "chien"),
    ("cat", "cat", "chat"),
    ("bird", "bird", "oiseau"),
    ("horse", "horse", "cheval"),
    ("cow", "cow", "vache"),
    ("fish", "fish", "poisson"),
    ("insect", "insect", "insecte"),
    ("baby", "baby", "bébé"),
    ("child", "child", "enfant"),
    ("group", "group of people", "groupe"),
    ("selfie", "selfie", "selfie"),
    ("beach", "beach", "plage"),
    ("sea", "sea", "mer"),
    ("lake", "lake", "lac"),
    ("river", "river", "rivière"),
    ("mountain", "mountain", "montagne"),
    ("snow", "snow", "neige"),
    ("forest", "forest", "forêt"),
    ("garden", "garden", "jardin"),
    ("flower", "flower", "fleur"),
    ("tree", "tree", "arbre"),
    ("field", "field", "champ"),
    ("desert", "desert", "désert"),
    ("sky", "sky", "ciel"),
    ("sunset", "sunset", "coucher de soleil"),
    ("night", "night", "nuit"),
    ("city", "city", "ville"),
    ("street", "street", "rue"),
    ("building", "building", "bâtiment"),
    ("church", "church", "église"),
    ("monument", "monument", "monument"),
    ("bridge", "bridge", "pont"),
    ("house", "house", "maison"),
    ("room", "room", "pièce"),
    ("kitchen", "kitchen", "cuisine"),
    ("car", "car", "voiture"),
    ("bicycle", "bicycle", "vélo"),
    ("motorcycle", "motorcycle", "moto"),
    ("bus", "bus", "bus"),
    ("train", "train", "train"),
    ("plane", "plane", "avion"),
    ("boat", "boat", "bateau"),
    ("food", "food", "nourriture"),
    ("cake", "cake", "gâteau"),
    ("drink", "drink", "boisson"),
    ("fruit", "fruit", "fruit"),
    ("restaurant", "restaurant", "restaurant"),
    ("party", "party", "fête"),
    ("birthday", "birthday", "anniversaire"),
    ("wedding", "wedding", "mariage"),
    ("christmas", "Christmas", "Noël"),
    ("concert", "concert", "concert"),
    ("sport", "sport", "sport"),
    ("swimming_pool", "swimming pool", "piscine"),
    ("ski", "skiing", "ski"),
    ("hiking", "hiking", "randonnée"),
    ("camping", "camping", "camping"),
    ("toy", "toy", "jouet"),
    ("book", "book", "livre"),
    ("computer", "computer", "ordinateur"),
    ("art", "art", "art"),
];

/// What a photo of a document is, by the zero-shot prompts that recognise it. Photos are
/// anything else.
pub const DOCUMENT_PROMPTS: &[(Option<&str>, &str)] = &[
    (None, "a photo of people"),
    (None, "a photo of a landscape"),
    (None, "a photo of an animal"),
    (None, "a photo of food"),
    (None, "a photo of a city street"),
    (None, "a photo of a room"),
    (None, "a photo of an object"),
    (Some("document"), "a scanned document with text"),
    (Some("document"), "a photo of a printed letter"),
    (Some("receipt"), "a photo of a shop receipt"),
    (Some("receipt"), "a photo of an invoice"),
    (Some("screenshot"), "a screenshot of a phone screen"),
    (Some("screenshot"), "a screenshot of a website"),
];

/// The prompt a CLIP model reads for a tag.
pub fn prompt(english: &str) -> String {
    format!("a photo of a {english}")
}

/// Whether `label` is in the vocabulary.
pub fn known(label: &str) -> bool {
    TAGS.iter().any(|t| t.0 == label)
}

/// The labels a search word names, in English or French ("chien" and "dogs" both find `dog`).
pub fn labels_for(query: &str) -> Vec<&'static str> {
    let q = fold(query);
    if q.is_empty() {
        return Vec::new();
    }
    TAGS.iter()
        .filter(|(label, en, fr)| {
            [*label, *en, *fr].iter().any(|name| {
                let n = fold(name);
                n == q || n == q.trim_end_matches('s') || q.split(' ').any(|w| w == n)
            })
        })
        .map(|t| t.0)
        .collect()
}

/// Lowercase without accents, for matching.
fn fold(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            '_' => ' ',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_in_both_languages() {
        assert_eq!(labels_for("dog"), vec!["dog"]);
        assert_eq!(labels_for("Dogs"), vec!["dog"]);
        assert_eq!(labels_for("chien"), vec!["dog"]);
        assert_eq!(labels_for("foret"), vec!["forest"]);
        assert_eq!(labels_for("Noël"), vec!["christmas"]);
        assert_eq!(labels_for("swimming pool"), vec!["swimming_pool"]);
        assert!(labels_for("my dog at the beach").contains(&"beach"));
        assert!(labels_for("").is_empty());
        assert!(labels_for("zzz").is_empty());
    }

    #[test]
    fn labels_are_unique() {
        let mut l: Vec<_> = TAGS.iter().map(|t| t.0).collect();
        l.sort();
        l.dedup();
        assert_eq!(l.len(), TAGS.len());
        assert!(known("cat") && !known("dragon"));
    }
}
