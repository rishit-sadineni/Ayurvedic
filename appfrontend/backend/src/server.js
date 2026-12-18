import dotenv from 'dotenv';
dotenv.config();

import app from './app.js';
import { connectDatabase } from './config/db.js';

const PORT = Number(process.env.PORT || 5000);

async function startServer() {
  await connectDatabase();
  app.listen(PORT, () => {
    console.log(`[AURVEDHA Backend] Running on http://127.0.0.1:${PORT}`);
  });
}

startServer();
