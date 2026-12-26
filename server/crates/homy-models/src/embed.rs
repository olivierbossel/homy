//! Text embeddings: passages and searches in one vector space, so documents are found by meaning.
//! Expects a sentence model with `model.onnx` (token vectors out) and its `tokenizer.json`, such as
//! multilingual E5.
//!
//! These models put every text in a narrow corner of their space: an unrelated passage is almost as
//! close to a search as the right one, so no fixed similarity tells them apart. The vectors made here
//! are centered on neutral texts first (what any letter, or any search, has in common), and what
//! remains is the subject. Changing the neutral texts changes the space: vectors stored before must
//! be made again (see `ModelSpec::vectors`).

use crate::{Data, Input, ModelError, ModelSpec, Result, Runtime, vision};
use std::path::Path;
use tokenizers::{EncodeOptions, Tokenizer, TruncationParams};
use tokio::sync::OnceCell;

const MODEL: &str = "model.onnx";
pub(crate) const TOKENIZER: &str = "tokenizer.json";

/// Letters and papers about nothing in particular, in the languages of a Swiss household.
const NEUTRAL_PASSAGES: &[&str] = &[
    "Confirmation de commande\nMadame, Monsieur, nous vous remercions de votre commande. Livraison prévue sous cinq jours ouvrables. Avec nos meilleures salutations.",
    "Invitation à l'assemblée générale\nLes membres sont convoqués le jeudi 12 mars à 19h30. Ordre du jour: comptes, élections, divers.",
    "Courrier officiel\nSuite à votre demande du 4 mai, nous vous informons que votre dossier est complet. Rue Principale 1, 1000 Ville.",
    "Reçu\nTotal 45.90, TVA incluse. Payé par carte. Merci de votre visite.",
    "Conditions générales\nLe client accepte les présentes conditions. Le for juridique est au siège de la société.",
    "Order confirmation\nDear customer, thank you for your order. Your parcel will be delivered within five working days. Kind regards.",
    "Notice of meeting\nMembers are invited to the annual meeting on Thursday at 7.30 pm. Agenda: accounts, elections, other business.",
    "Official letter\nFollowing your request of 4 May, we inform you that your file is complete. 1 Main Street, London.",
    "Receipt\nTotal 45.90 including VAT. Paid by card. Thank you for your visit.",
    "Terms and conditions\nThe customer accepts these terms. The company may change them at any time with written notice.",
    "Bestellbestätigung\nSehr geehrte Damen und Herren, vielen Dank für Ihre Bestellung. Die Lieferung erfolgt innert fünf Arbeitstagen. Freundliche Grüsse.",
    "Einladung zur Versammlung\nDie Mitglieder treffen sich am Donnerstag um 19.30 Uhr. Traktanden: Rechnung, Wahlen, Verschiedenes.",
    "Mode d'emploi\nLisez attentivement ces instructions avant la première utilisation et conservez-les.",
    "Notes\n- rappeler Paul\n- acheter du pain\n- réserver les billets",
    "Certificat\nNous certifions que la personne nommée ci-dessus a participé au cours du 3 au 7 octobre.",
    "Report\nThis document describes the results of the project, the next steps and the people in charge.",
];

/// Searches about nothing in particular.
const NEUTRAL_QUERIES: &[&str] = &[
    "document",
    "lettre",
    "papiers",
    "letter from the office",
    "travel",
    "musique",
    "sport",
    "ordinateur",
    "weather",
    "histoire",
    "santé",
    "money",
    "maison",
    "Schule",
    "book",
    "family",
    "rendez-vous",
    "where is my contract",
    "combien ça coûte",
    "shopping",
];

/// What a text is for: some models want to be told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextRole {
    /// What a member searches.
    Query,
    /// Part of a document to find.
    Passage,
}

/// What a text model needs besides its session, kept once loaded.
pub(crate) struct TextModel {
    tokenizer: Tokenizer,
    /// The mean vector of the neutral searches and of the neutral passages.
    centers: OnceCell<(Vec<f32>, Vec<f32>)>,
}

impl TextModel {
    pub(crate) fn load(tokenizer: &Path) -> Result<Self> {
        Ok(Self {
            tokenizer: tokenizers::from_file(tokenizer).map_err(failed)?,
            centers: OnceCell::new(),
        })
    }

    /// Token ids, cut at what these models read (512 tokens).
    fn encode(&self, text: String) -> Result<Vec<i64>> {
        let options = EncodeOptions::default().with_truncation(TruncationParams::default());
        let encoded = self
            .tokenizer
            .encode(text, &options)
            .wait()
            .map_err(failed)?;
        Ok(encoded
            .first()
            .map(|e| e.ids().iter().map(|i| i64::from(*i)).collect())
            .unwrap_or_default())
    }
}

fn failed(e: impl std::fmt::Display) -> ModelError {
    ModelError::Runtime(e.to_string())
}

fn mean<'a>(vectors: impl Iterator<Item = &'a [f32]>, dim: usize) -> Vec<f32> {
    let mut sum = vec![0.0; dim];
    let mut n = 0.0f32;
    for v in vectors {
        sum.iter_mut().zip(v).for_each(|(s, x)| *s += x);
        n += 1.0;
    }
    sum.iter_mut().for_each(|s| *s /= n.max(1.0));
    sum
}

impl Runtime {
    /// The vector of each text (unit length, or zero for a text that says nothing). Texts run one by one: side by side, a quantized
    /// model gives each a slightly different vector depending on its neighbours.
    pub async fn embed_texts(
        &self,
        spec: &ModelSpec,
        texts: &[String],
        role: TextRole,
    ) -> Result<Vec<Vec<f32>>> {
        let model = self.text_model(spec, TOKENIZER).await?;
        let centers = model
            .centers
            .get_or_try_init(|| async {
                Ok::<_, ModelError>((
                    self.center(spec, &model, NEUTRAL_QUERIES, TextRole::Query)
                        .await?,
                    self.center(spec, &model, NEUTRAL_PASSAGES, TextRole::Passage)
                        .await?,
                ))
            })
            .await?;
        let center = match role {
            TextRole::Query => &centers.0,
            TextRole::Passage => &centers.1,
        };
        let mut out = Vec::with_capacity(texts.len());
        for t in texts {
            let mut v = self.embed_one(spec, &model, t, role).await?;
            v.iter_mut().zip(center).for_each(|(x, c)| *x -= c);
            // Nothing left: the text is about nothing in particular, and close to no other.
            if vision::dot(&v, &v) < 1e-6 {
                v.fill(0.0);
            }
            vision::normalize(&mut v);
            out.push(v);
        }
        Ok(out)
    }

    async fn center(
        &self,
        spec: &ModelSpec,
        model: &TextModel,
        texts: &[&str],
        role: TextRole,
    ) -> Result<Vec<f32>> {
        let mut all = Vec::with_capacity(texts.len());
        for t in texts {
            all.push(self.embed_one(spec, model, t, role).await?);
        }
        let dim = all.first().map_or(0, Vec::len);
        Ok(mean(all.iter().map(Vec::as_slice), dim))
    }

    /// The model's own vector for a text: the mean of its token vectors, unit length.
    async fn embed_one(
        &self,
        spec: &ModelSpec,
        model: &TextModel,
        text: &str,
        role: TextRole,
    ) -> Result<Vec<f32>> {
        let prefix = match role {
            TextRole::Query => &spec.query_prefix,
            TextRole::Passage => &spec.passage_prefix,
        };
        let ids = model.encode(format!("{prefix}{text}"))?;
        let tokens = ids.len();
        let inputs = self
            .input_names(spec, MODEL)?
            .iter()
            .map(|name| {
                let data = match name.as_str() {
                    "input_ids" => ids.clone(),
                    "attention_mask" => vec![1; tokens],
                    "token_type_ids" => vec![0; tokens],
                    other => return Err(failed(format!("unknown input {other}"))),
                };
                Ok(Input {
                    shape: vec![1, tokens as i64],
                    data: Data::I64(data),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let out = self
            .run(spec, MODEL, inputs)
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| failed("the model returned nothing"))?;
        let dim = match out.shape[..] {
            [1, t, dim] if t == tokens as i64 && dim > 0 => dim as usize,
            _ => return Err(failed(format!("unexpected output {:?}", out.shape))),
        };
        let mut v = mean(out.data.chunks_exact(dim), dim);
        vision::normalize(&mut v);
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mean_of_vectors() {
        let v = [1.0, 0.0, 3.0, 4.0];
        assert_eq!(mean([&v[..2], &v[2..]].into_iter(), 2), [2.0, 2.0]);
    }

    /// Runs the default model when `HOMY_TEST_EMBED_DIR` names a folder holding its files.
    #[tokio::test]
    async fn the_default_model_finds_by_meaning() {
        let Ok(dir) = std::env::var("HOMY_TEST_EMBED_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let spec = crate::Catalog::builtin()
            .default_for(crate::Capability::Embeddings)
            .unwrap()
            .clone();
        let root = std::env::temp_dir().join(format!("homy-embed-{}", std::process::id()));
        std::fs::create_dir_all(root.join(&spec.id)).unwrap();
        for f in [MODEL, TOKENIZER] {
            std::fs::copy(dir.join(f), root.join(&spec.id).join(f)).unwrap();
        }
        let rt = Runtime::new(crate::Store::new(&root), 1, 4);
        rt.self_test(&spec).await.unwrap();
        let docs = [
            "Contrat de bail\nLe locataire loue un appartement de 4 pièces au 2e étage. Le loyer mensuel est de CHF 1'950, charges comprises. Le bail se résilie trois mois à l'avance.",
            "Facture Swisscom\nInternet et téléphone mobile, décembre. Montant à payer CHF 84.50 jusqu'au 31 janvier.",
            "Police d'assurance ménage\nLa Mobilière couvre le vol, l'incendie et les dégâts d'eau. Franchise CHF 200.",
            "Carnet de vaccination\nTétanos, rougeole et hépatite B, administrés par le Dr Rossi, pédiatre.",
            "Washing machine user manual\nTo clean the filter, open the flap at the bottom and turn the knob to the left.",
            "Carte grise\nVéhicule Skoda Octavia, première mise en circulation 2019, plaque VD 123 456.",
            "Bulletin scolaire\nMathématiques 5, français 4.5, allemand 4. Fanny est une élève attentive.",
            "Déclaration d'impôt 2025\nRevenu imposable, fortune et déductions du couple pour le canton de Vaud.",
        ];
        let docs: Vec<String> = docs.iter().map(|d| d.to_string()).collect();
        let start = std::time::Instant::now();
        let passages = rt
            .embed_texts(&spec, &docs, TextRole::Passage)
            .await
            .unwrap();
        println!("{} passages in {:?}", docs.len(), start.elapsed());
        // (search, the document it is about; none for a search about nothing here)
        let searches: [(&str, Option<usize>); 20] = [
            ("rent of the flat", Some(0)),
            ("how do I end my lease", Some(0)),
            ("loyer", Some(0)),
            ("abonnement internet", Some(1)),
            ("phone bill", Some(1)),
            ("cambriolage", Some(2)),
            ("water damage cover", Some(2)),
            ("vaccines", Some(3)),
            ("piqûres des enfants", Some(3)),
            ("lave-linge", Some(4)),
            ("nettoyer la machine à laver", Some(4)),
            ("voiture", Some(5)),
            ("car registration", Some(5)),
            ("notes de l'école", Some(6)),
            ("school report", Some(6)),
            ("taxes", Some(7)),
            ("recette de gâteau au chocolat", None),
            ("dinosaur", None),
            ("billet d'avion Tokyo", None),
            ("guitar chords", None),
        ];
        let min = spec.search_min.unwrap() as f32;
        let (mut right, mut silent) = (0, 0);
        for (q, about) in searches {
            let v = rt
                .embed_texts(&spec, &[q.to_string()], TextRole::Query)
                .await
                .unwrap();
            let mut s: Vec<(usize, f32)> = passages
                .iter()
                .map(|p| vision::dot(&v[0], p))
                .enumerate()
                .collect();
            s.sort_by(|a, b| b.1.total_cmp(&a.1));
            println!("{q:32} {about:?} {:?}", &s[..3]);
            match about {
                Some(i) => right += usize::from(s[0].0 == i && s[0].1 >= min),
                None => silent += usize::from(s[0].1 < min),
            }
        }
        println!("right {right}/16, nothing found for {silent}/4 unrelated searches");
        assert!(right >= 13 && silent >= 3, "{right}/16, {silent}/4");
        std::fs::remove_dir_all(root).unwrap();
    }
}
