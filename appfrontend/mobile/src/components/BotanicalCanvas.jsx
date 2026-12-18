import React from 'react';
import { StyleSheet, View } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { COLORS } from '../theme/colors';

export default function BotanicalCanvas({ children, style }) {
  return (
    <View style={[styles.root, style]}>
      <LinearGradient
        colors={['#183D28', '#122C1D', '#0B1910']}
        locations={[0, 0.46, 1]}
        start={{ x: 0.25, y: 0 }}
        end={{ x: 0.75, y: 1 }}
        style={StyleSheet.absoluteFill}
      />
      {/* Subtle sunlit emerald, lime, and water bokeh orbs */}
      <View pointerEvents="none" style={styles.orbTop} />
      <View pointerEvents="none" style={styles.orbRight} />
      <View pointerEvents="none" style={styles.orbBottom} />
      {children}
    </View>
  );
}

const styles = StyleSheet.create({
  root: {
    flex: 1,
    backgroundColor: COLORS.bg,
  },
  orbTop: {
    position: 'absolute',
    top: -40,
    alignSelf: 'center',
    width: 320,
    height: 300,
    borderRadius: 160,
    backgroundColor: 'rgba(181, 244, 59, 0.12)',
  },
  orbRight: {
    position: 'absolute',
    top: 160,
    right: -80,
    width: 240,
    height: 240,
    borderRadius: 120,
    backgroundColor: 'rgba(112, 201, 245, 0.08)',
  },
  orbBottom: {
    position: 'absolute',
    bottom: -40,
    left: -60,
    width: 260,
    height: 240,
    borderRadius: 130,
    backgroundColor: 'rgba(36, 122, 66, 0.26)',
  },
});
