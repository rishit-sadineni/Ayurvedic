import React from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import { NavigationContainer, DarkTheme, DefaultTheme } from '@react-navigation/native';
import { createBottomTabNavigator } from '@react-navigation/bottom-tabs';
import { SafeAreaProvider } from 'react-native-safe-area-context';
import { StatusBar } from 'expo-status-bar';

import { SettingsProvider, useTheme } from './src/context/SettingsContext';
import GlassBottomNav from './src/components/GlassBottomNav';
import HomeScreen from './src/screens/HomeScreen';
import CameraScreen from './src/screens/CameraScreen';
import ChatScreen from './src/screens/ChatScreen';
import ExploreScreen from './src/screens/ExploreScreen';
import SettingsScreen from './src/screens/SettingsScreen';
import ProfileScreen from './src/screens/ProfileScreen';

const Tab = createBottomTabNavigator();

class AppErrorBoundary extends React.Component {
  constructor(props) {
    super(props);
    this.state = { hasError: false, message: '' };
  }

  static getDerivedStateFromError(err) {
    return { hasError: true, message: err?.message || 'Unexpected render error' };
  }

  render() {
    if (this.state.hasError) {
      return (
        <View style={errStyles.wrap}>
          <Text style={errStyles.title}>AUSHIQ — Screen Reload Required</Text>
          <Text style={errStyles.msg}>{this.state.message}</Text>
          <Pressable
            onPress={() => this.setState({ hasError: false, message: '' })}
            style={errStyles.btn}
          >
            <Text style={errStyles.btnText}>Try Again</Text>
          </Pressable>
        </View>
      );
    }
    return this.props.children;
  }
}

const errStyles = StyleSheet.create({
  wrap: {
    flex: 1,
    backgroundColor: '#0B3B2B',
    alignItems: 'center',
    justifyContent: 'center',
    padding: 24,
    gap: 12,
  },
  title: { color: '#F8F6ED', fontSize: 18, fontWeight: '700' },
  msg: { color: '#DCE9C5', fontSize: 13, textAlign: 'center' },
  btn: {
    backgroundColor: '#8BCB55',
    paddingHorizontal: 20,
    paddingVertical: 10,
    borderRadius: 999,
  },
  btnText: { color: '#0B3B2B', fontWeight: '700' },
});

function ThemedNavigation() {
  const { theme, isDark } = useTheme();
  const baseNavTheme = isDark ? DarkTheme : DefaultTheme;
  const navTheme = {
    ...baseNavTheme,
    colors: {
      ...baseNavTheme.colors,
      background: theme.bg,
      card: theme.dark,
      text: theme.ink,
      primary: theme.lime,
      border: theme.glassBorder,
    },
  };

  return (
    <NavigationContainer theme={navTheme}>
      <StatusBar style={theme.statusBarStyle} backgroundColor={theme.bg} />
      <Tab.Navigator
        initialRouteName="Home"
        screenOptions={{ headerShown: false }}
        tabBar={(props) => <GlassBottomNav {...props} />}
      >
        <Tab.Screen name="Home" component={HomeScreen} />
        <Tab.Screen name="Identify" component={CameraScreen} />
        <Tab.Screen name="AI" component={ChatScreen} />
        <Tab.Screen name="Explore" component={ExploreScreen} />
        <Tab.Screen name="Settings" component={SettingsScreen} />
        {/* Profile is accessed via the top avatar icon across screens, separate from Settings */}
        <Tab.Screen name="Profile" component={ProfileScreen} />
      </Tab.Navigator>
    </NavigationContainer>
  );
}

export default function App() {
  return (
    <AppErrorBoundary>
      <SafeAreaProvider>
        <SettingsProvider>
          <ThemedNavigation />
        </SettingsProvider>
      </SafeAreaProvider>
    </AppErrorBoundary>
  );
}
