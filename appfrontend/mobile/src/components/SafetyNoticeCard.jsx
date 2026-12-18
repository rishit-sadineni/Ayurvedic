import React from 'react';
import { StyleSheet, Text, View } from 'react-native';
import { Ionicons } from '@expo/vector-icons';
import { COLORS } from '../theme/colors';

export default function SafetyNoticeCard({ notice, urgent = false }) {
  const text =
    notice ||
    'Educational Ayurvedic decision-support only. Outputs do not constitute a medical diagnosis or treatment plan.';

  return (
    <View
      style={[
        styles.card,
        {
          backgroundColor: urgent ? COLORS.redBg : COLORS.amberBg,
          borderColor: urgent ? COLORS.redBorder : COLORS.amberBorder,
        },
      ]}
    >
      <Ionicons
        name={urgent ? 'warning-outline' : 'shield-checkmark-outline'}
        size={18}
        color={urgent ? COLORS.redText : COLORS.gold}
        style={styles.icon}
      />
      <Text style={[styles.text, { color: urgent ? COLORS.redText : COLORS.amberText }]}>
        {text}
      </Text>
    </View>
  );
}

const styles = StyleSheet.create({
  card: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    borderWidth: 1,
    borderRadius: 16,
    padding: 12,
    gap: 10,
  },
  icon: {
    marginTop: 2,
  },
  text: {
    flex: 1,
    fontSize: 12,
    lineHeight: 18,
    fontWeight: '600',
  },
});
