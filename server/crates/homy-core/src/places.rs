//! Naming where a photo was taken, offline: the nearest city of more than 15,000 people (GeoNames,
//! bundled with the server) within [`MAX_KM`]. No location leaves the server.

use flate2::read::GzDecoder;
use serde::Serialize;
use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;
use utoipa::ToSchema;

/// Farther than this from any city, a place has no name.
pub const MAX_KM: f64 = 50.0;
const EARTH_KM: f64 = 6371.0;
const DATA: &[u8] = include_bytes!("../data/places.tsv.gz");

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Place {
    pub city: String,
    pub country: String,
    /// ISO 3166 code, like `CH`.
    pub country_code: String,
}

struct City {
    name: String,
    country: u16,
    lat: f64,
    lon: f64,
}

struct Index {
    countries: Vec<(String, String)>,
    cities: Vec<City>,
    /// Cities by 1° cell.
    grid: HashMap<(i32, i32), Vec<u32>>,
}

fn cell(lat: f64, lon: f64) -> (i32, i32) {
    (lat.floor() as i32, lon.floor() as i32)
}

fn load() -> Index {
    let mut text = String::new();
    GzDecoder::new(DATA)
        .read_to_string(&mut text)
        .expect("bundled places data");
    let mut countries: Vec<(String, String)> = Vec::new();
    let mut codes: HashMap<String, u16> = HashMap::new();
    let mut cities = Vec::new();
    let mut grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
    let mut in_cities = false;
    for line in text.lines() {
        match line {
            "#countries" => continue,
            "#cities" => {
                in_cities = true;
                continue;
            }
            _ => {}
        }
        let f: Vec<&str> = line.split('\t').collect();
        if !in_cities {
            if let [code, name] = f[..] {
                codes.insert(code.into(), countries.len() as u16);
                countries.push((code.into(), name.into()));
            }
            continue;
        }
        let [name, code, lat, lon] = f[..] else {
            continue;
        };
        let (Ok(lat), Ok(lon)) = (lat.parse::<f64>(), lon.parse::<f64>()) else {
            continue;
        };
        let country = match codes.get(code) {
            Some(&i) => i,
            None => {
                codes.insert(code.into(), countries.len() as u16);
                countries.push((code.into(), code.into()));
                countries.len() as u16 - 1
            }
        };
        grid.entry(cell(lat, lon))
            .or_default()
            .push(cities.len() as u32);
        cities.push(City {
            name: name.into(),
            country,
            lat,
            lon,
        });
    }
    Index {
        countries,
        cities,
        grid,
    }
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(load)
}

/// Great-circle distance in kilometres.
pub fn distance_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = p2 - p1;
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * EARTH_KM * a.sqrt().min(1.0).asin()
}

/// The city nearest to a point, if one is within [`MAX_KM`].
pub fn nearest(lat: f64, lon: f64) -> Option<Place> {
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    let idx = index();
    let (cy, cx) = cell(lat, lon);
    // One degree of longitude shrinks towards the poles: look further east and west there.
    let span_lon = ((MAX_KM / (111.0 * lat.to_radians().cos().max(0.01))).ceil() as i32).min(180);
    let mut best: Option<(f64, &City)> = None;
    for dy in -1..=1 {
        for dx in -span_lon..=span_lon {
            let x = (cx + dx + 180).rem_euclid(360) - 180;
            let Some(ids) = idx.grid.get(&(cy + dy, x)) else {
                continue;
            };
            for &i in ids {
                let c = &idx.cities[i as usize];
                let d = distance_km(lat, lon, c.lat, c.lon);
                if d <= MAX_KM && best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, c));
                }
            }
        }
    }
    best.map(|(_, c)| {
        let (code, country) = &idx.countries[c.country as usize];
        Place {
            city: c.name.clone(),
            country: country.clone(),
            country_code: code.clone(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_nearest_city() {
        let p = nearest(46.2044, 6.1432).unwrap();
        assert_eq!((p.city.as_str(), p.country_code.as_str()), ("Geneva", "CH"));
        assert_eq!(p.country, "Switzerland");
        let p = nearest(38.7223, -9.1393).unwrap();
        assert_eq!(
            (p.city.as_str(), p.country.as_str()),
            ("Lisbon", "Portugal")
        );
        let p = nearest(-33.8688, 151.2093).unwrap();
        assert_eq!(p.country_code, "AU");
    }

    #[test]
    fn far_from_any_city_has_no_name() {
        // The middle of the Pacific.
        assert_eq!(nearest(-30.0, -140.0), None);
        assert_eq!(nearest(91.0, 0.0), None);
    }

    #[test]
    fn distances() {
        let d = distance_km(46.2044, 6.1432, 46.948, 7.4474);
        assert!((d - 129.0).abs() < 3.0, "{d}");
    }
}
