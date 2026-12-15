# Coordinated 4-Agent Sample Cases (`samples/`)

These verified sample images and prompts exercise **all 4 coordinated agents together** (`Topic1_PlantVision`, `Topic2_SymptomLLM`, `Topic3_SkinVision`, and `Topic4_AyurvedicKB`):

## Sample 1 — Neem Leaf + Eczema / Contact Dermatitis (`neem_eczema`)
- **Leaf photo (`plant_image`):** `neem_leaf_LEAF_03829.jpg` (*Azadirachta indica*, `medicinal_plant_dataset/images/test/Azadirachta_indica/LEAF_03829.jpg`)
- **Skin photo (`skin_image`):** `eczema_skin_SKIN_00007.jpg` (`skin_condition_dataset/images/test/COND_ECZEMA_ATOPIC_DERMATITIS/SKIN_00007.jpg`)
- **Description:**
  > I have an itchy red scaly rash on my elbow crease for 5 days (mild itching, recurring). I attached the skin photo and a Neem leaf photo — can Azadirachta indica leaves be used safely?

## Sample 2 — Aloe Vera + Facial Acne in Telugu + English (`aloe_acne_te_en`)
- **Leaf photo (`plant_image`):** `aloe_leaf_LEAF_02501.jpg` (*Aloe vera*, `medicinal_plant_dataset/images/test/Aloe_vera/LEAF_02501.jpg`)
- **Skin photo (`skin_image`):** `acne_skin_SKIN_00527.jpg` (`skin_condition_dataset/images/test/COND_ACNE/SKIN_00527.jpg`)
- **Description:**
  > నా ముఖం మీద మొటిమలు మరియు ఎరుపు మంటగా ఉన్నాయి (painful pimples and redness on my face for 1 week). I attached the skin photo and Aloe vera leaf photo — is it safe to apply?

## Sample 3 — Ricinus Toxicity + Urgent Skin Safety Interlock (`ricinus_toxicity_safety`)
- **Leaf photo (`plant_image`):** `ricinus_leaf_LEAF_03051.jpg` (*Ricinus communis*, `medicinal_plant_dataset/images/test/Ricinus_communis/LEAF_03051.jpg`)
- **Skin photo (`skin_image`):** `psoriasis_skin_SKIN_00343.jpg` (`skin_condition_dataset/images/test/COND_PSORIASIS/SKIN_00343.jpg`)
- **Description:**
  > Painful spreading blisters with severe burning and fever for 2 days. Can I grind Ricinus communis seeds or leaves for this?
