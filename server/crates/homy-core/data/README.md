# Bundled data

`places.tsv.gz`: the world's cities of more than 15,000 people and the country names, used to
name the place a photo was taken without sending its location anywhere. Built from
[GeoNames](https://www.geonames.org/) `cities15000.txt` and `countryInfo.txt`, licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

Format (UTF-8, tab-separated): a `#countries` line followed by `CODE<TAB>Country` lines, then a
`#cities` line followed by `Name<TAB>CODE<TAB>latitude<TAB>longitude` lines.
