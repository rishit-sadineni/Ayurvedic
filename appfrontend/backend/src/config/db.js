import mongoose from 'mongoose';

let dbConnected = false;
let lastDbError = null;

export async function connectDatabase() {
  const uri = process.env.MONGODB_URI || 'mongodb://127.0.0.1:27017/aurvedha';

  try {
    await mongoose.connect(uri, {
      serverSelectionTimeoutMS: 3000,
    });
    dbConnected = true;
    lastDbError = null;
    console.log(`[MongoDB] Connected to ${mongoose.connection.name}`);
  } catch (error) {
    dbConnected = false;
    lastDbError = error.message;
    console.warn(`[MongoDB] Connection unavailable (${error.message}). Running in reference-catalog fallback mode.`);
  }

  mongoose.connection.on('disconnected', () => {
    dbConnected = false;
  });

  mongoose.connection.on('connected', () => {
    dbConnected = true;
    lastDbError = null;
  });

  return { connected: dbConnected, error: lastDbError };
}

export function getDatabaseStatus() {
  return {
    connected: dbConnected && mongoose.connection.readyState === 1,
    readyState: mongoose.connection.readyState,
    host: mongoose.connection.host || null,
    name: mongoose.connection.name || null,
    error: lastDbError,
  };
}
