"""Extract a balanced 100-species evaluation set (15 images/species = 1,500 images) from Plant100-CLS."""

from __future__ import annotations

import io
import json
import random
import zipfile
from collections import defaultdict
from pathlib import Path

from huggingface_hub import hf_hub_download
from PIL import Image, ImageOps

DATASET_ID = "chandrabhuma/Plant100-CLS"
ZIP_FILE = "Plant100_CLS.zip"

# Mapping from exact zip folder name -> (scientific_name, common_name)
SPECIES_METADATA: dict[str, tuple[str, str]] = {
    "Acalypha_indica": ("Acalypha indica", "Indian Acalypha"),
    "Agave_americana": ("Agave americana", "Century Plant"),
    "Alstonia_scholaris": ("Alstonia scholaris", "Devil Tree / Saptaparni"),
    "Amaranthus_1": ("Amaranthus", "Amaranth"),
    "Annona_squamosa": ("Annona squamosa", "Custard Apple / Sitaphal"),
    "Araucaria_heterophylla": ("Araucaria heterophylla", "Norfolk Island Pine"),
    "Areca_palm": ("Dypsis lutescens", "Areca Palm"),
    "Artemisia_argyi": ("Artemisia argyi", "Mugwort"),
    "Azadirachta_indica": ("Azadirachta indica", "Neem"),
    "Black_plum": ("Syzygium cumini", "Jamun / Black Plum"),
    "Bougainvillea_glabra": ("Bougainvillea glabra", "Bougainvillea"),
    "Burle_Marx": ("Philodendron burle-marxii", "Burle Marx Plant"),
    "Buxus_sinica": ("Buxus sinica", "Boxwood"),
    "Calotropis_gigantea": ("Calotropis gigantea", "Crown Flower / Arka"),
    "Cardboard_palm": ("Zamia furfuracea", "Cardboard Cycad"),
    "Carissa_carandas": ("Carissa carandas", "Karonda"),
    "Catharanthus_roseus": ("Catharanthus roseus", "Periwinkle / Sadabahar"),
    "Ceanothus": ("Ceanothus", "California Lilac"),
    "Chrysanthemum": ("Chrysanthemum", "Chrysanthemum"),
    "Cinnamomum_camphora": ("Cinnamomum camphora", "Camphor Tree / Karpura"),
    "Citrus_sinensis": ("Citrus sinensis", "Sweet Orange"),
    "Clerodendrum_phlomidis": ("Clerodendrum phlomidis", "Arni / Agnimantha"),
    "Coleus_scutellarioides": ("Coleus scutellarioides", "Coleus"),
    "Copper_leaf": ("Acalypha wilkesiana", "Copperleaf"),
    "Cordyline_fruticosa": ("Cordyline fruticosa", "Ti Plant"),
    "Crassula_ovata": ("Crassula ovata", "Jade Plant"),
    "Crossandra_infundibuliformis": ("Crossandra infundibuliformis", "Firecracker Flower"),
    "Curcuma_caesia": ("Curcuma caesia", "Black Turmeric"),
    "Cycas_revoluta": ("Cycas revoluta", "Sago Palm"),
    "Datura": ("Datura", "Thorn Apple / Dhattura"),
    "Dryopteris_filix_mas": ("Dryopteris filix-mas", "Male Fern"),
    "Duranta_erecta": ("Duranta erecta", "Golden Dewdrop"),
    "Epipremnum_aureum": ("Epipremnum aureum", "Money Plant / Pothos"),
    "Eucalyptus_globulus": ("Eucalyptus globulus", "Blue Gum / Nilgiri"),
    "Euphorbia_milli": ("Euphorbia milii", "Crown of Thorns"),
    "Ficus_benjamina": ("Ficus benjamina", "Weeping Fig"),
    "Ficus_elastica": ("Ficus elastica", "Rubber Plant"),
    "Ficus_microcarpa": ("Ficus microcarpa", "Banyan Fig"),
    "Ficus_religiosa": ("Ficus religiosa", "Peepal / Ashvattha"),
    "Firmiana_simplex": ("Firmiana simplex", "Chinese Parasol Tree"),
    "Four_leaf_clovers": ("Marsilea quadrifolia", "Four-Leaf Clover"),
    "Genus_rosa": ("Rosa", "Rose"),
    "Gleditsia_triacanthos": ("Gleditsia triacanthos", "Honey Locust"),
    "Gossypium": ("Gossypium", "Cotton / Karpasa"),
    "Graptophyllum_pictum": ("Graptophyllum pictum", "Caricature Plant"),
    "Gymnocladus_dioicus": ("Gymnocladus dioicus", "Kentucky Coffeetree"),
    "Gynura_procumbens": ("Gynura procumbens", "Longevity Spinach"),
    "Hibiscus_cannabinus": ("Hibiscus cannabinus", "Kenaf"),
    "Hibiscus_rosa_sinensis": ("Hibiscus rosa-sinensis", "China Rose / Japa"),
    "Hibiscus_sabdariffa": ("Hibiscus sabdariffa", "Roselle / Gongura"),
    "Hippeastrum_striatum": ("Hippeastrum striatum", "Amaryllis"),
    "Ipomoea_aquatica": ("Ipomoea aquatica", "Water Spinach"),
    "Iresine_herbstii": ("Iresine herbstii", "Bloodleaf"),
    "Ixora_coccinea": ("Ixora coccinea", "Jungle Geranium / Rangan"),
    "Jasminum": ("Jasminum", "Jasmine"),
    "Jasminum_sambac": ("Jasminum sambac", "Arabian Jasmine / Mallika"),
    "Kaffir_lime": ("Citrus hystrix", "Kaffir Lime"),
    "Kalanchoe_pinnata": ("Kalanchoe pinnata", "Miracle Leaf / Parnabija"),
    "Lawsonia_inermis": ("Lawsonia inermis", "Henna / Madayantika"),
    "Mangifera_indica": ("Mangifera indica", "Mango / Amra"),
    "Manilkara_zapota": ("Manilkara zapota", "Sapodilla / Chikoo"),
    "Millingtonia_hortensis": ("Millingtonia hortensis", "Indian Cork Tree"),
    "Mirabilis_jalapa": ("Mirabilis jalapa", "Four O'Clock Flower"),
    "Miracle_tree": ("Moringa oleifera", "Moringa / Drumstick Tree"),
    "Monoon_longifolium": ("Monoon longifolium", "Ashoka Tree"),
    "Morpankhi": ("Platycladus orientalis", "Morpankhi / Peacock Plant"),
    "Murraya_koenigii": ("Murraya koenigii", "Curry Leaf"),
    "Murraya_paniculata": ("Murraya paniculata", "Orange Jasmine"),
    "Musa_paradisiaca": ("Musa paradisiaca", "Banana / Kadali"),
    "Ocimum_tenuiflorum": ("Ocimum tenuiflorum", "Tulsi / Holy Basil"),
    "Opuntia_ficus_indica": ("Opuntia ficus-indica", "Prickly Pear"),
    "Pandanus_amaryllifolius": ("Pandanus amaryllifolius", "Screwpine / Kewda"),
    "Pandanus_veitchii": ("Pandanus veitchii", "Variegated Screwpine"),
    "Pandanuses": ("Pandanus", "Pandanus"),
    "Philodendron": ("Philodendron", "Philodendron"),
    "Phyllanthus_emblica": ("Phyllanthus emblica", "Amla / Indian Gooseberry"),
    "Piper_betle": ("Piper betle", "Betel Leaf / Tambula"),
    "Pithecellobium_dulce": ("Pithecellobium dulce", "Manila Tamarind"),
    "Plumeria": ("Plumeria", "Frangipani"),
    "Plumeria_pudica": ("Plumeria pudica", "Bridal Bouquet"),
    "Polyscias_fruticosa": ("Polyscias fruticosa", "Ming Aralia"),
    "Pongamia_pinnata": ("Pongamia pinnata", "Indian Beech / Karanja"),
    "Portulacaria_afra": ("Portulacaria afra", "Elephant Bush"),
    "Psidium_guajava": ("Psidium guajava", "Guava / Peruka"),
    "Punica_granatum": ("Punica granatum", "Pomegranate / Dadima"),
    "Purple_allamanda": ("Allamanda blanchetii", "Purple Allamanda"),
    "Ricinus_communis": ("Ricinus communis", "Castor / Eranda"),
    "Sansevieria_trifasciata": ("Dracaena trifasciata", "Snake Plant"),
    "Sida_cordifolia": ("Sida cordifolia", "Country Mallow / Bala"),
    "Sorghum_bicolor": ("Sorghum bicolor", "Sorghum / Jowar"),
    "Stachytarpheta_jamaicensis": ("Stachytarpheta jamaicensis", "Blue Porterweed"),
    "Syzygium_myrtifolium": ("Syzygium myrtifolium", "Brush Cherry"),
    "Tagetes": ("Tagetes", "Marigold"),
    "Tecoma_stans": ("Tecoma stans", "Yellow Bells"),
    "Terminalia_catappa": ("Terminalia catappa", "Indian Almond"),
    "Tinospora_cordifolia": ("Tinospora cordifolia", "Giloy / Guduchi"),
    "Ulmus": ("Ulmus", "Elm"),
    "Urtica_dioica": ("Urtica dioica", "Stinging Nettle"),
    "Wire_weed_sida_caprinifolia": ("Sida acuta", "Wire Weed"),
    "Ziziphus": ("Ziziphus", "Jujube / Badara"),
}


def extract_plant100(
    output_dir: Path,
    per_class: int = 15,
    seed: int = 42,
) -> dict:
    try:
        zip_path = hf_hub_download(
            DATASET_ID, ZIP_FILE, repo_type="dataset", local_files_only=True
        )
    except Exception:
        zip_path = hf_hub_download(DATASET_ID, ZIP_FILE, repo_type="dataset")

    with zipfile.ZipFile(zip_path) as zf:
        by_folder: dict[str, list[str]] = defaultdict(list)
        for member in zf.namelist():
            if member.endswith("/") or not member.lower().endswith(
                (".jpg", ".jpeg", ".png", ".webp")
            ):
                continue
            folder = member.split("/")[-2]
            if folder in SPECIES_METADATA:
                by_folder[folder].append(member)

        rng = random.Random(seed)
        output_dir.mkdir(parents=True, exist_ok=True)
        classes_list = []
        samples = []

        sorted_folders = sorted(SPECIES_METADATA.keys())
        for class_id, folder in enumerate(sorted_folders):
            sci_name, common_name = SPECIES_METADATA[folder]
            classes_list.append(
                {
                    "class_id": class_id,
                    "folder": folder,
                    "scientific": sci_name,
                    "common": common_name,
                }
            )
            candidates = sorted(by_folder[folder])
            rng.shuffle(candidates)
            cls_dir = output_dir / folder
            cls_dir.mkdir(parents=True, exist_ok=True)

            saved_count = 0
            for member in candidates:
                if saved_count >= per_class:
                    break
                try:
                    raw = zf.read(member)
                    img = Image.open(io.BytesIO(raw))
                    img = ImageOps.exif_transpose(img).convert("RGB")
                    img.thumbnail((640, 640))
                    fname = f"{folder}_{saved_count:03d}.jpg"
                    img.save(cls_dir / fname, format="JPEG", quality=92)
                    samples.append(
                        {
                            "id": len(samples),
                            "class_id": class_id,
                            "folder": folder,
                            "scientific_name": sci_name,
                            "common_name": common_name,
                            "split": "support" if saved_count < 5 else "test",
                            "relative_path": f"{folder}/{fname}",
                        }
                    )
                    saved_count += 1
                except Exception:
                    continue

    manifest = {
        "dataset_id": DATASET_ID,
        "seed": seed,
        "per_class": per_class,
        "num_classes": len(classes_list),
        "total_images": len(samples),
        "classes": classes_list,
        "samples": samples,
    }
    (output_dir / "manifest.json").write_text(
        json.dumps(manifest, indent=2), encoding="utf-8"
    )
    return manifest


if __name__ == "__main__":
    out = Path(__file__).resolve().parent / "benchmark_data" / "plant100"
    info = extract_plant100(out, per_class=15, seed=42)
    print(
        f"Extracted {info['total_images']} images across {info['num_classes']} species into {out}"
    )
