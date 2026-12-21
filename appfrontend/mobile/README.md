# AUSHIQ Mobile App (React Native + Expo)

Mobile companion for **AUSHIQ — Nature Meets Intelligence** matching the platform's deep forest green, emerald, warm gold, ivory, and white botanical UI — with **no login screen**, opening directly into:

1. **Camera Control (`CameraScreen`)**: Live camera viewfinder (`Leaf` / `Skin` scan modes), flash cycle (`OFF` / `ON` / `AUTO`), zoom (`1x` / `1.5x` / `2x`), framing grid toggle, front/back camera flip, gallery picker, Top-3 predictions with confidence bars, Grad-CAM visual attention preview, and one-tap handoff to the AI Chatbox.
2. **AI Chatbox (`ChatScreen`)**: Conversational bilingual (English + Telugu / `తెలుగు`) symptom and botanical assistant with optional leaf or skin photo attachment for multimodal queries, quick sample prompts, urgent red-flag notices, and Explainable AI traces.
3. **Settings (`SettingsScreen`)**: Configurable Backend API URL with live `/api/health` connection testing, preferred language (`Auto`, `English`, `Telugu`), default camera scan mode, Grad-CAM & XAI toggles, and chat history reset.

---

## Run on Your Smartphone (Expo Go)

### 1. Start the Backend & ML Service on Your PC
Make sure FastAPI (`port 8000`) and Express (`port 5000`) are running on your computer.

Find your PC's local Wi-Fi IPv4 address:
```powershell
ipconfig
```
(Example: `192.168.1.25`)

### 2. Start the Expo Dev Server
```powershell
cd mobile
npm install
npx expo start
```

### 3. Open on Phone
1. Install **Expo Go** from the Google Play Store (Android) or Apple App Store (iOS).
2. Connect your phone to the **same Wi-Fi network** as your PC.
3. Scan the QR code shown in the terminal using Expo Go (Android) or the Camera app (iOS).
4. Open the **Settings** tab in AUSHIQ Mobile, enter `http://<YOUR_PC_IP>:5000/api` (e.g. `http://192.168.1.25:5000/api`), and tap **Test Connection**.

---

## Build a Standalone Android APK (EAS Build)

1. Install EAS CLI and log in to an Expo account:
   ```powershell
   npm install -g eas-cli
   eas login
   ```
2. Configure & build a preview APK:
   ```powershell
   cd mobile
   eas build:configure
   eas build -p android --profile preview
   ```
3. Download and install the generated `.apk` on any Android device.
