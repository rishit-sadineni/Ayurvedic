---
license: cc-by-4.0
language:
- en
- sa
pretty_name: Age Ayurveda Nighantu
size_categories:
- 1K<n<10K
task_categories:
- text-generation
- question-answering
tags:
- ayurveda
- medicinal-plants
- materia-medica
- traditional-medicine
- india
- pharmacopoeia
configs:
- config_name: pages
  data_files: data/pages.parquet
  default: true
- config_name: composition
  data_files: data/composition.parquet
- config_name: taxonomy
  data_files: data/taxonomy.parquet
- config_name: dravyaguna
  data_files: data/dravyaguna.parquet
- config_name: compounds
  data_files: data/compounds.parquet
- config_name: research
  data_files: data/research.parquet
- config_name: practitioners
  data_files: data/practitioners.parquet
- config_name: qa
  data_files: data/qa.parquet
---

# Age Ayurveda Nighantu

A *nighantu* is the classical Ayurvedic lexicon of medicinal substances. This dataset is the text and
data of a modern one, the [Age Ayurveda Nighantu](https://nighantu.ageayurveda.com): a referenced
encyclopedia of Ayurvedic herbs, classical formulations, minerals, instruments and concepts.

## What is in it

| Config | One row is | Notes |
|---|---|---|
| `pages` (default) | one page of the encyclopedia | `url`, `kind`, `slug`, `title`, `summary`, `text` (Markdown). 1,108 pages, about 1.1 million words. Every link is absolute, and every page carries its canonical URL. |
| `composition` | one ingredient row of a classical formulation | Transcribed from the Ayurvedic Formulary of India and checked row by row against the printed book, cited to part and entry number. |
| `taxonomy` | one botanical name | Resolved against the GBIF backbone, with Wikidata and NCBI identifiers where they exist. |
| `dravyaguna` | one drug's classical properties | Rasa, guna, virya, vipaka and karma as published on the site. |
| `compounds` | one phytochemical constituent | With the herbs it occurs in. |
| `research` | one cited paper | PubMed ID or DOI, and the pages that cite it. |
| `practitioners` | one Ayurvedic practice location in India | Named practitioner(s), practice name, full address with PIN, business phone, the source URL for each of those, the date checked and the listing's page on the site. A practice is admitted only when all four are published by the practice itself or an official list. |
| `qa` | one question and its answer | Short answers to the questions people ask about classical formulations: ingredients and the Formulary dose for every formulation with a transcribed Formulary entry, plus traditional use and safety for the pages that show an "in brief" summary. Each row carries the page URL and its source. Doses are the book's figures for the classical preparation, not advice. |

Page types in `pages`: herbs (505), lexicon terms (277), formulations (143), practice (43), reference
(53), devices (37), concepts (28), glossary (14), buyer guides (6) and texts (2).

## How it was made

The monographs restructure and extend the Amidha Ayurveda Herb Database, used under CC BY 4.0, with
classical citations, pharmacopoeia identities and editorial layers added. Claims are written as what a
classical text says or what a study reported. Uncertainty is stated rather than hidden, and the site
keeps a public [corrections log](https://nighantu.ageayurveda.com/corrections/). The full statement of
sources, and of where the work is weakest, is at
[/how-we-source/](https://nighantu.ageayurveda.com/how-we-source/).

## The practitioner table is a dated snapshot

Each release of the `practitioners` table records the directory as it stood on its `snapshot_date`.
A listing is not an endorsement, rating or referral. Practices can correct or remove their listing at
any time through the [listing form](https://nighantu.ageayurveda.com/practitioners/submit/). A removed
listing leaves the next release, but earlier releases stay in this repository's history, as they do
for any versioned dataset. If you use this table, take the latest release and treat older ones as
superseded; for a single practice, the live page in the `url` column is the current record. Email
addresses and patient testimonials are left out of the dataset.

## Use and limits

- **Not medical advice.** This is an educational reference. No practitioner has reviewed the
  monographs line by line, so do not cite it as clinically reviewed.
- Traditional uses are reported as traditional uses, not as findings that a substance treats a
  condition.
- Pages about the publisher's own products are not included.

## Licence and attribution

Reference content is licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Brand
names, product names and product photography are not licensed. Attribute to *Age Ayurveda, Nighantu*,
with a link to the page used, and carry the Amidha Ayurveda Herb Database credit with any
redistribution.

## Citation

Persistent identifier: [doi:10.5281/zenodo.22805684](https://doi.org/10.5281/zenodo.22805684)
(Zenodo concept DOI). Wikidata: [Q141494735](https://www.wikidata.org/wiki/Q141494735).

```bibtex
@misc{ageayurveda_nighantu,
  author    = {{Age Ayurveda}},
  title     = {Age Ayurveda Nighantu},
  publisher = {Zenodo},
  doi       = {10.5281/zenodo.22805684},
  url       = {https://nighantu.ageayurveda.com}
}
```
