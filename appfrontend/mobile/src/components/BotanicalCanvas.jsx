import React from 'react';
import { StyleSheet, View } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { useTheme } from '../context/SettingsContext';

export default function BotanicalCanvas({ children, style }) {
  const { theme } = useTheme();
  return (
    <View style={[styles.root, { backgroundColor: theme.bg }, style]}>
      <LinearGradient
        colors={theme.canvasGradient}
        locations={[0, 0.46, 1]}
        start={{ x: 0.25, y: 0 }}
        end={{ x: 0.75, y: 1 }}
        style={StyleSheet.absoluteFill}
      />
      <View pointerEvents="none" style={[styles.orbTop, { backgroundColor: theme.orbTop }]} />
      <View pointerEvents="none" style={[styles.orbRight, { backgroundColor: theme.orbRight }]} />
      <View pointerEvents="none" style={[styles.orbBottom, { backgroundColor: theme.orbBottom }]} />
      {children}
    </View>
  );
}

const styles = StyleSheet.create({
  root: {
    flex: 1,
  },
  orbTop: {
    position: 'absolute',
    top: -40,
    alignSelf: 'center',
    width: 320,
    height: 300,
    borderRadius: 160,
  },
  orbRight: {
    position: 'absolute',
    top: 160,
    right: -80,
    width: 240,
    height: 240,
    borderRadius: 120,
  },
  orbBottom: {
    position: 'absolute',
    bottom: -40,
    left: -60,
    width: 260,
    height: 240,
    borderRadius: 130,
  },
});
